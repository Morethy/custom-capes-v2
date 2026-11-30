//! Client-side custom capes from a public GitHub registry.

mod cache;
mod config;
mod identity;
mod index;
mod md5;
mod native;
mod net;
mod png;
mod remote;
mod runtime;
mod sha256;
mod worker;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use mod_api::{
    ClientHost, ClientLevelLoadEvent, ClientSetupContext, ClientSetupEvent, ClientTickPreEvent,
    Hooks,
};

use runtime::{Runtime, lock};
use worker::{Job, WorkerPool};

pub use remote::{RemoteCape, remote_cape, remote_cape_image};

pub const MOD_ID: &str = "custom_capes";

static INIT: OnceLock<()> = OnceLock::new();
static RUNTIME: OnceLock<Arc<Mutex<Runtime>>> = OnceLock::new();
static POOL: OnceLock<WorkerPool> = OnceLock::new();

#[derive(Default)]
struct CustomCapes;

#[mod_api::sunrise_mod]
impl Hooks for CustomCapes {
    fn client_setup(&self, host: &mut dyn ClientSetupContext, _event: &mut ClientSetupEvent) {
        if !host.on(MOD_ID) {
            return;
        }
        let Some(dir) = native::instance_dir() else {
            return;
        };
        initialize(dir);
    }

    fn client_level_load(&self, host: &mut dyn ClientHost, _event: &mut ClientLevelLoadEvent<'_>) {
        if !host.on(MOD_ID) {
            return;
        }
        let instance_dir = host.instance_dir();
        initialize(instance_dir.clone());
        let uuid = host.local_player().map(|player| player.uuid());
        observe_profile(uuid, None);
        let result = native::install(&instance_dir, uuid);
        finish_native(result, &instance_dir, uuid);
        submit(Job::Refresh(instance_dir, uuid));
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        if !host.on(MOD_ID) {
            return;
        }
        let instance_dir = host.instance_dir();
        if INIT.get().is_none() {
            initialize(instance_dir);
            return;
        }
        let uuid = host.local_player().map(|player| player.uuid());
        let profile_key = if uuid.is_none() {
            native::selected_key(&instance_dir)
        } else {
            None
        };
        if !observe_profile(uuid, profile_key) {
            return;
        }
        let result = native::install(&instance_dir, uuid);
        finish_native(result, &instance_dir, uuid);
        submit(Job::Refresh(instance_dir, uuid));
    }
}

pub(crate) fn finish_native(
    result: Result<Option<String>, String>,
    dir: &Path,
    uuid: Option<u128>,
) {
    if native::local_hidden(dir, uuid) {
        eprintln!("[custom_capes] local cape is hidden; keeping the game choice");
        return;
    }
    match result {
        Ok(Some(id)) => eprintln!("[custom_capes] native cape installed: {id}"),
        Ok(None) => {}
        Err(error) => eprintln!("[custom_capes] native cape failed: {error}"),
    }
}

pub fn initialize(instance_dir: PathBuf) {
    if INIT.get().is_some() {
        return;
    }
    let runtime = Arc::new(Mutex::new(Runtime::new()));
    let pool = WorkerPool::new(Arc::clone(&runtime));
    if INIT.set(()).is_err() {
        return;
    }
    let _ = RUNTIME.set(runtime);
    let _ = POOL.set(pool);
    submit(Job::Init(instance_dir));
}

fn observe_profile(uuid: Option<u128>, profile_key: Option<String>) -> bool {
    let Some(runtime) = RUNTIME.get() else {
        return false;
    };
    let mut runtime = lock(runtime);
    let changed = runtime.last_local_player != uuid || runtime.last_profile_key != profile_key;
    runtime.last_local_player = uuid;
    runtime.last_profile_key = profile_key;
    changed
}

fn submit(job: Job) {
    if let Some(pool) = POOL.get() {
        pool.submit(job);
    }
}
