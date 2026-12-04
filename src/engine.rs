//! Background worker: scans snapshots, stores observations, and cracks structure seeds.

use crate::config::FeatureKind;
use crate::model::{BiomeObs, Scan, StructureObs};
use mod_api::{ChunkSnapshot, Host, HostBlockStates};
use sft_engine::crack::{self, Obs};
use sft_engine::world::World;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread;

struct Shared {
    status: String,
    world: Option<Arc<World>>,
    structures: Vec<StructureObs>,
    biomes: Vec<BiomeObs>,
    seen_structures: HashSet<(FeatureKind, (i32, i32))>,
    seen_biomes: HashSet<String>,
    seeds: Vec<i64>,
    running: bool,
    scanned: HashSet<(String, [i32; 2])>,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            status: "preparing worldgen data...".to_owned(),
            world: None,
            structures: Vec::new(),
            biomes: Vec::new(),
            seen_structures: HashSet::new(),
            seen_biomes: HashSet::new(),
            seeds: Vec::new(),
            running: false,
            scanned: HashSet::new(),
        }
    }
}

enum Job {
    Chunk {
        dimension: String,
        chunk: [i32; 2],
        snapshot: ChunkSnapshot,
        metadata: Arc<dyn mod_api::BlockMetadata + Send + Sync>,
    },
    Search,
}

static SHARED: OnceLock<Arc<Mutex<Shared>>> = OnceLock::new();
static JOBS: OnceLock<Sender<Job>> = OnceLock::new();
static SAVED: OnceLock<PathBuf> = OnceLock::new();

fn shared() -> Arc<Mutex<Shared>> {
    SHARED
        .get_or_init(|| Arc::new(Mutex::new(Shared::default())))
        .clone()
}

fn lock() -> MutexGuard<'static, Shared> {
    SHARED
        .get_or_init(|| Arc::new(Mutex::new(Shared::default())))
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

pub fn start(data_dir: PathBuf, saved: PathBuf) {
    let shared = shared();
    let _ = SAVED.set(saved);
    let (send, receive) = channel();
    if JOBS.set(send).is_err() {
        return;
    }
    let spawned = thread::Builder::new()
        .name("seedcrackerx-engine".to_owned())
        .spawn(move || run(data_dir, receive, shared));
    if let Err(error) = spawned {
        lock().status = format!("engine thread failed: {error}");
    }
}

fn run(data_dir: PathBuf, jobs: std::sync::mpsc::Receiver<Job>, shared: Arc<Mutex<Shared>>) {
    {
        let mut state = shared.lock().unwrap_or_else(|p| p.into_inner());
        state.status = "loading worldgen data...".to_owned();
    }
    match World::load(&data_dir) {
        Ok(world) => {
            let mut state = shared.lock().unwrap_or_else(|p| p.into_inner());
            state.status = "watching chunks".to_owned();
            state.world = Some(Arc::new(world));
        }
        Err(error) => {
            shared.lock().unwrap_or_else(|p| p.into_inner()).status =
                format!("worldgen data unavailable: {error}");
        }
    }

    while let Ok(job) = jobs.recv() {
        match job {
            Job::Chunk {
                dimension,
                chunk,
                snapshot,
                metadata,
            } => {
                let config = crate::config_snapshot();
                let scan = crate::detect::scan(&*metadata, &snapshot, &dimension, &config);
                let mut state = shared.lock().unwrap_or_else(|p| p.into_inner());
                state.scanned.insert((dimension.clone(), chunk));
                let added = merge(&mut state, scan);
                if added > 0 {
                    save(&state);
                }
                let search = added > 0 && !state.running && !state.structures.is_empty();
                drop(state);
                if search {
                    start_search();
                }
            }
            Job::Search => start_search(),
        }
    }
}

fn merge(state: &mut Shared, scan: Scan) -> usize {
    let mut new_structures = 0usize;
    for observation in scan.structures {
        if state
            .seen_structures
            .insert((observation.kind, observation.chunk))
        {
            new_structures += 1;
            state.structures.push(observation);
        }
    }
    let mut new_biomes = 0usize;
    for observation in scan.biomes {
        if state.seen_biomes.insert(observation.biome.clone()) {
            new_biomes += 1;
            state.biomes.push(observation);
        }
    }
    state.structures.sort();
    if new_structures > 0 || new_biomes > 0 {
        state.status = format!(
            "{} structures, {} biomes",
            state.structures.len(),
            state.biomes.len()
        );
    }
    new_structures
}

fn save(state: &Shared) {
    let Some(path) = SAVED.get() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let text = state
        .structures
        .iter()
        .map(|observation| {
            format!(
                "{};{};{}",
                observation.kind.key(),
                observation.chunk.0,
                observation.chunk.1
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let _ = fs::write(path, text);
}

pub fn restore() -> Result<usize, String> {
    let Some(path) = SAVED.get() else {
        return Err("no save location is available".to_owned());
    };
    let text = fs::read_to_string(path).map_err(|error| format!("no saved structures: {error}"))?;
    let mut restored = 0usize;
    let mut state = lock();
    for line in text.lines() {
        let mut parts = line.split(';');
        let (Some(kind), Some(x), Some(z), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Some(kind) = FeatureKind::parse(kind) else {
            continue;
        };
        let (Ok(x), Ok(z)) = (x.parse::<i32>(), z.parse::<i32>()) else {
            continue;
        };
        if state.seen_structures.insert((kind, (x, z))) {
            state.structures.push(StructureObs {
                kind,
                chunk: (x, z),
                pos: [x * 16, 0, z * 16],
            });
            restored += 1;
        }
    }
    state.structures.sort();
    if restored > 0 {
        state.status = format!(
            "restored {restored} structures; {} total",
            state.structures.len()
        );
    }
    Ok(restored)
}

pub fn reload(host: &mut dyn Host) -> usize {
    let chunks = {
        let state = lock();
        state.scanned.iter().cloned().collect::<Vec<_>>()
    };
    for (dimension, chunk) in &chunks {
        observe(host, dimension, *chunk);
    }
    chunks.len()
}

pub fn observe(host: &mut dyn Host, dimension: &str, chunk: [i32; 2]) {
    let Some(level) = host.level(dimension) else {
        return;
    };
    let Some(chunk_ref) = host.chunk(level, chunk) else {
        return;
    };
    let Some(snapshot) = chunk_ref.snapshot(host) else {
        return;
    };
    let Some(metadata) = host.block_states().metadata() else {
        return;
    };
    if let Some(jobs) = JOBS.get() {
        let _ = jobs.send(Job::Chunk {
            dimension: dimension.to_owned(),
            chunk,
            snapshot,
            metadata,
        });
    }
}

pub fn fail(message: String) {
    lock().status = message;
}

pub fn request_search() {
    if let Some(jobs) = JOBS.get() {
        let _ = jobs.send(Job::Search);
    } else {
        lock().status = "engine is not running".to_owned();
    }
}

fn start_search() {
    let (world, observations) = {
        let state = lock();
        let Some(world) = state.world.clone() else {
            drop(state);
            lock().status = "worldgen data is not loaded".to_owned();
            return;
        };
        (world, state.structures.clone())
    };
    let mut obs = Vec::new();
    let mut seen = HashSet::new();
    for observation in observations {
        let Some(name) = observation.kind.structure_set() else {
            continue;
        };
        let Some((set, only)) = world.structures.resolve(name) else {
            continue;
        };
        if only.is_some() {
            continue;
        }
        let chunk = observation.chunk;
        if seen.insert((set, chunk)) {
            obs.push(Obs { set, chunk });
        }
    }
    if obs.len() < 2 {
        lock().status = "not enough structure observations to crack yet".to_owned();
        return;
    }
    {
        let mut state = lock();
        if state.running {
            state.status = "crack already running".to_owned();
            return;
        }
        state.running = true;
        state.status = "cracking structure seed...".to_owned();
    }
    let shared = shared();
    let spawned = thread::Builder::new()
        .name("seedcrackerx-search".to_owned())
        .spawn(move || {
            let result = search(world, obs);
            let mut state = shared.lock().unwrap_or_else(|p| p.into_inner());
            state.running = false;
            match result {
                Ok(seeds) if seeds.is_empty() => {
                    state.status = "no structure seed matched these observations".to_owned()
                }
                Ok(seeds) => {
                    state.status = format!("{} structure seed(s) matched", seeds.len());
                    state.seeds = seeds;
                }
                Err(error) => state.status = format!("crack: {error}"),
            }
        });
    if let Err(error) = spawned {
        let mut state = lock();
        state.running = false;
        state.status = format!("crack thread failed: {error}");
    }
}

fn search(world: Arc<World>, observations: Vec<Obs>) -> Result<Vec<i64>, String> {
    let plan = crack::plan_up_to(&world.structures, &observations, 30)?;
    if plan.work > 1 << 40 {
        return Err(format!(
            "{} seeds is too much work; add more structure observations",
            plan.work
        ));
    }
    let found = crack::run(
        &world.structures,
        &plan,
        &AtomicBool::new(false),
        &AtomicU64::new(0),
    )?;
    Ok(found)
}

pub fn clear() {
    let mut state = lock();
    state.structures.clear();
    state.biomes.clear();
    state.seen_structures.clear();
    state.seen_biomes.clear();
    state.seeds.clear();
    state.scanned.clear();
    if let Some(path) = SAVED.get() {
        let _ = fs::remove_file(path);
    }
    state.status = "observations cleared".to_owned();
}

pub fn status() -> String {
    lock().status.clone()
}

pub fn counts() -> (usize, usize, usize) {
    let state = lock();
    (
        state.structures.len(),
        state.biomes.len(),
        state.seeds.len(),
    )
}

pub fn seeds() -> Vec<i64> {
    lock().seeds.clone()
}

pub fn structures() -> Vec<StructureObs> {
    lock().structures.clone()
}
