use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use crate::cache;
use crate::config::Config;
use crate::index::Index;

pub struct Runtime {
    pub config: Config,
    pub base_url: String,
    pub mirror_url: String,
    pub instance_dir: Option<PathBuf>,
    pub cache_root: Option<PathBuf>,
    pub index: Option<Index>,
    pub remote_images: HashMap<String, Vec<u8>>,
    pub remote_requests: HashMap<String, Instant>,
    pub last_local_player: Option<u128>,
    pub last_profile_key: Option<String>,
}

impl Runtime {
    pub fn new() -> Self {
        let config = Config::default();
        Self {
            config: config.clone(),
            base_url: config.base_url.clone(),
            mirror_url: config.mirror_url.clone(),
            instance_dir: None,
            cache_root: None,
            index: None,
            remote_images: HashMap::new(),
            remote_requests: HashMap::new(),
            last_local_player: None,
            last_profile_key: None,
        }
    }

    pub fn configure(&mut self, instance_dir: PathBuf, config: Config) {
        self.config = config.clone();
        self.base_url = config.base_url.clone();
        self.mirror_url = config.mirror_url.clone();
        self.cache_root = Some(cache::root(&instance_dir));
        self.instance_dir = Some(instance_dir);
    }
}

pub fn lock(runtime: &Arc<Mutex<Runtime>>) -> MutexGuard<'_, Runtime> {
    runtime.lock().unwrap_or_else(|poison| poison.into_inner())
}
