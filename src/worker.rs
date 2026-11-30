use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::cache;
use crate::config;
use crate::index::Index;
use crate::native;
use crate::net;
use crate::png;
use crate::remote;
use crate::runtime::{Runtime, lock};

pub enum Job {
    Init(PathBuf),
    Refresh(PathBuf, Option<u128>),
    RemoteCape(String),
}

pub struct WorkerPool {
    queue: Arc<(Mutex<VecDeque<Job>>, Condvar)>,
}

impl WorkerPool {
    pub fn new(runtime: Arc<Mutex<Runtime>>) -> Self {
        let queue = Arc::new((Mutex::new(VecDeque::new()), Condvar::new()));
        {
            let queue = Arc::clone(&queue);
            let _ = std::thread::Builder::new()
                .name("custom-capes".to_owned())
                .spawn(move || {
                    loop {
                        let job = {
                            let (lock, ready) = &*queue;
                            let mut jobs = lock.lock().unwrap_or_else(|poison| poison.into_inner());
                            while jobs.is_empty() {
                                jobs = ready
                                    .wait(jobs)
                                    .unwrap_or_else(|poison| poison.into_inner());
                            }
                            jobs.pop_front()
                        };
                        match job {
                            Some(Job::Init(instance_dir)) => process_init(&runtime, instance_dir),
                            Some(Job::Refresh(instance_dir, uuid)) => {
                                process_refresh(&runtime, instance_dir, uuid)
                            }
                            Some(Job::RemoteCape(hash)) => process_remote_cape(&runtime, &hash),
                            None => {}
                        }
                    }
                });
        }
        Self { queue }
    }

    pub fn submit(&self, job: Job) {
        let (lock, ready) = &*self.queue;
        let mut jobs = lock.lock().unwrap_or_else(|poison| poison.into_inner());
        jobs.push_back(job);
        ready.notify_one();
    }
}

fn process_init(runtime: &Arc<Mutex<Runtime>>, instance_dir: PathBuf) {
    let config = config::load_or_default(&instance_dir);
    lock(runtime).configure(instance_dir.clone(), config);
    refresh_index(runtime);
    process_cleanup(runtime);
    prepare_native(runtime, &instance_dir, None);
}

fn process_refresh(runtime: &Arc<Mutex<Runtime>>, instance_dir: PathBuf, uuid: Option<u128>) {
    {
        let mut runtime = lock(runtime);
        let config = config::load_or_default(&instance_dir);
        runtime.configure(instance_dir.clone(), config);
    }
    refresh_index(runtime);
    prepare_native(runtime, &instance_dir, uuid);
}

fn prepare_native(
    runtime: &Arc<Mutex<Runtime>>,
    instance_dir: &std::path::Path,
    uuid: Option<u128>,
) {
    let (root, base, mirror) = {
        let runtime = lock(runtime);
        (
            runtime.cache_root.clone(),
            runtime.base_url.clone(),
            runtime.mirror_url.clone(),
        )
    };
    let Some(root) = root else {
        crate::finish_native(Ok(None), instance_dir, uuid);
        return;
    };
    if let Some(hash) = native::wanted_hash(instance_dir, uuid) {
        ensure_cape(&root, &base, &mirror, &hash);
    }
    let installed = native::install(instance_dir, uuid);
    crate::finish_native(installed, instance_dir, uuid);
    for hash in native::wanted_hashes(instance_dir) {
        ensure_cape(&root, &base, &mirror, &hash);
    }
}

fn ensure_cape(root: &std::path::Path, base: &str, mirror: &str, hash: &str) {
    if let Some(bytes) = cache::read_cape(root, hash) {
        if png::decode_cape(&bytes, hash).is_ok() {
            return;
        }
        cache::remove_cape(root, hash);
    }
    match fetch_cape(base, mirror, hash) {
        Ok(bytes) => {
            if let Err(error) = cache::write_cape(root, hash, &bytes) {
                eprintln!("[custom_capes] could not cache cape {hash}: {error}");
            }
        }
        Err(error) => eprintln!("[custom_capes] cape fetch failed for {hash}: {error}"),
    }
}

fn process_remote_cape(runtime: &Arc<Mutex<Runtime>>, hash: &str) {
    let (root, base, mirror) = {
        let runtime = lock(runtime);
        (
            runtime.cache_root.clone(),
            runtime.base_url.clone(),
            runtime.mirror_url.clone(),
        )
    };
    let Some(root) = root else {
        return;
    };
    if load_remote_cape(runtime, &root, hash) {
        return;
    }
    match fetch_cape(&base, &mirror, hash) {
        Ok(bytes) => match cache::write_cape(&root, hash, &bytes) {
            Ok(()) => {
                if !load_remote_cape(runtime, &root, hash) {
                    eprintln!("[custom_capes] could not decode cape {hash}");
                }
            }
            Err(error) => eprintln!("[custom_capes] could not cache cape {hash}: {error}"),
        },
        Err(error) => eprintln!("[custom_capes] cape fetch failed for {hash}: {error}"),
    }
}

fn load_remote_cape(runtime: &Arc<Mutex<Runtime>>, root: &std::path::Path, hash: &str) -> bool {
    let sprite = remote::sprite(hash);
    if lock(runtime).remote_images.contains_key(&sprite) {
        return true;
    }
    let Some(bytes) = cache::read_cape(root, hash) else {
        return false;
    };
    match png::decode_cape(&bytes, hash) {
        Ok(rgba) => {
            lock(runtime).remote_images.insert(sprite, rgba);
            true
        }
        Err(error) => {
            eprintln!("[custom_capes] invalid cached cape {hash}: {error}");
            cache::remove_cape(root, hash);
            false
        }
    }
}

fn process_index(runtime: &Arc<Mutex<Runtime>>) {
    let (instance_dir, base, mirror, enabled) = {
        let mut runtime = lock(runtime);
        let instance_dir = runtime.instance_dir.clone();
        let mut enabled = true;
        if let Some(dir) = &instance_dir {
            let config = config::load_or_default(dir);
            enabled = config.enabled;
            runtime.configure(dir.clone(), config);
        }
        (
            instance_dir,
            runtime.base_url.clone(),
            runtime.mirror_url.clone(),
            enabled,
        )
    };
    let Some(instance_dir) = instance_dir else {
        return;
    };
    if !enabled {
        return;
    }
    let root = cache::root(&instance_dir);
    if let Some(index) = cache::read_index(&root) {
        lock(runtime).index = Some(index);
    }
    match fetch_index(&base, &mirror) {
        Ok(index) => {
            if let Err(error) = cache::write_index(&root, &index) {
                eprintln!("[custom_capes] could not cache index: {error}");
            }
            lock(runtime).index = Some(index);
        }
        Err(error) => eprintln!("[custom_capes] index fetch failed: {error}"),
    }
}

fn process_cleanup(runtime: &Arc<Mutex<Runtime>>) {
    let root = {
        let runtime = lock(runtime);
        runtime.cache_root.clone()
    };
    let Some(root) = root else {
        return;
    };
    let removed = cache::cleanup(&root, Duration::from_secs(30 * 24 * 60 * 60));
    if removed > 0 {
        eprintln!("[custom_capes] removed {removed} old capes");
    }
}

fn fetch_index(base: &str, mirror: &str) -> Result<Index, String> {
    match fetch_index_one(base) {
        Ok(index) => Ok(index),
        Err(base_error) => match fetch_index_one(mirror) {
            Ok(index) => Ok(index),
            Err(mirror_error) => Err(format!("{base_error}; mirror: {mirror_error}")),
        },
    }
}

fn fetch_index_one(base: &str) -> Result<Index, String> {
    let url = net::join(base, "index.json").ok_or_else(|| "invalid base URL".to_owned())?;
    let response = net::fetch(&url, net::INDEX_MAX).map_err(|error| error.to_string())?;
    Index::from_json(&response.body).map_err(|error| error.to_string())
}

fn fetch_cape(base: &str, mirror: &str, hash: &str) -> Result<Vec<u8>, String> {
    let path = format!("capes/{hash}.png");
    let mut errors = Vec::new();
    for base in [base, mirror] {
        let Some(url) = net::join(base, &path) else {
            errors.push("invalid base URL".to_owned());
            continue;
        };
        match net::fetch(&url, net::CAPE_MAX) {
            Ok(response) => match png::decode_cape(&response.body, hash) {
                Ok(_) => return Ok(response.body),
                Err(error) => errors.push(format!("{url}: {error}")),
            },
            Err(error) => errors.push(format!("{url}: {error}")),
        }
    }
    Err(errors.join("; "))
}

fn refresh_index(runtime: &Arc<Mutex<Runtime>>) {
    process_index(runtime);
}

#[cfg(test)]
mod tests {
    use super::{fetch_cape, fetch_index, load_remote_cape};
    use crate::png as cape_png;
    use crate::remote;
    use crate::runtime::{Runtime, lock};
    use crate::sha256;
    use std::sync::{Arc, Mutex};

    #[test]
    fn index_fetch_rejects_bad_base() {
        assert!(fetch_index("http://example.com/", "http://example.com/").is_err());
    }

    #[test]
    fn cape_fetch_rejects_bad_base() {
        assert!(
            fetch_cape(
                "http://example.com/",
                "http://example.com/",
                "0123456789abcdef"
            )
            .is_err()
        );
    }

    #[test]
    fn cape_fetch_can_decode_a_valid_png() {
        let bytes = make_png();
        let hash = sha256::hash16(&bytes);
        assert_eq!(
            cape_png::decode_cape(&bytes, &hash).unwrap().len(),
            64 * 64 * 4
        );
    }

    #[test]
    fn cached_remote_cape_loads_into_runtime() {
        let runtime = Arc::new(Mutex::new(Runtime::new()));
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("custom-capes-remote-{stamp}"));
        let bytes = make_png();
        let hash = sha256::hash16(&bytes);
        crate::cache::write_cape(&root, &hash, &bytes).unwrap();
        assert!(load_remote_cape(&runtime, &root, &hash));
        assert_eq!(
            lock(&runtime).remote_images[&remote::sprite(&hash)].len(),
            64 * 64 * 4
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    #[ignore = "requires a deployed registry; set CUSTOM_CAPES_LIVE_BASE and CUSTOM_CAPES_LIVE_CAPE"]
    fn live_registry_round_trip() {
        let base = std::env::var("CUSTOM_CAPES_LIVE_BASE").expect("CUSTOM_CAPES_LIVE_BASE");
        let mirror = std::env::var("CUSTOM_CAPES_LIVE_MIRROR").unwrap_or_else(|_| base.clone());
        let hash = std::env::var("CUSTOM_CAPES_LIVE_CAPE").expect("CUSTOM_CAPES_LIVE_CAPE");
        let index = fetch_index(&base, &mirror).expect("index fetch");
        let hash = hash.to_ascii_lowercase();
        assert!(
            index.uuids.values().any(|value| value == &hash)
                || index.names.values().any(|value| value == &hash)
        );
        let bytes = fetch_cape(&base, &mirror, &hash).expect("cape fetch");
        assert_eq!(
            cape_png::decode_cape(&bytes, &hash).unwrap().len(),
            64 * 64 * 4
        );
    }

    fn make_png() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = ::png::Encoder::new(&mut bytes, 64, 32);
            encoder.set_color(::png::ColorType::Rgba);
            encoder.set_depth(::png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(&vec![255u8; 64 * 32 * 4]).unwrap();
        }
        bytes
    }
}
