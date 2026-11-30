use std::time::{Duration, Instant};

use crate::worker::Job;

const RETRY: Duration = Duration::from_secs(60);
const SPRITE_PREFIX: &str = "capes/custom_capes/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteCape {
    Ready(String),
    Pending,
    Absent,
}

pub fn remote_cape(uuid: u128, name: Option<&str>) -> RemoteCape {
    let Some(runtime) = crate::RUNTIME.get() else {
        return RemoteCape::Absent;
    };
    let (state, job) = {
        let mut runtime = crate::runtime::lock(runtime);
        if !runtime.config.enabled
            || !runtime.config.show_others_capes
            || runtime.config.prefer_official_cape
        {
            return RemoteCape::Absent;
        }
        let Some(hash) = runtime.index.as_ref().and_then(|index| {
            index.resolve(uuid, name.unwrap_or(""), runtime.config.name_fallback)
        }) else {
            return RemoteCape::Absent;
        };
        let hash = hash.to_owned();
        let sprite = sprite(&hash);
        if runtime.remote_images.contains_key(&sprite) {
            return RemoteCape::Ready(sprite);
        }
        let Some(root) = runtime.cache_root.clone() else {
            return RemoteCape::Pending;
        };
        if let Some(bytes) = crate::cache::read_cape(&root, &hash) {
            match crate::png::decode_cape(&bytes, &hash) {
                Ok(rgba) => {
                    runtime.remote_images.insert(sprite.clone(), rgba);
                    return RemoteCape::Ready(sprite);
                }
                Err(_) => crate::cache::remove_cape(&root, &hash),
            }
        }
        let now = Instant::now();
        let request = runtime
            .remote_requests
            .get(&hash)
            .is_none_or(|at| now.duration_since(*at) >= RETRY);
        if request {
            runtime.remote_requests.insert(hash.clone(), now);
        }
        (
            RemoteCape::Pending,
            request.then(|| Job::RemoteCape(hash.clone())),
        )
    };
    if let Some(job) = job {
        crate::submit(job);
    }
    state
}

pub fn remote_cape_image(sprite: &str) -> Option<Vec<u8>> {
    let runtime = crate::RUNTIME.get()?;
    crate::runtime::lock(runtime)
        .remote_images
        .get(sprite)
        .cloned()
}

pub(crate) fn sprite(hash: &str) -> String {
    format!("{SPRITE_PREFIX}{hash}")
}
