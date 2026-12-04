//! SeedcrackerX 2.16.3, ported to Starling's native mod API.

mod commands;
mod config;
mod data;
mod detect;
mod engine;
mod model;
mod render;

use mod_api::{
    ChunkLoadEvent, ClientChunkLoadEvent, ClientHost, ClientSetupContext, ClientSetupEvent, Hooks,
    RegisterClientCommandsEvent, Registrar, RegistrationContext, ServerHost,
    SubmitCustomGeometryEvent,
};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

pub const MOD_ID: &str = "seedcrackerx";
pub const MOD_VERSION: &str = "2.16.3";

static CONFIG: OnceLock<Mutex<config::Config>> = OnceLock::new();
static CONFIG_DIR: OnceLock<PathBuf> = OnceLock::new();

#[derive(Default)]
struct SeedcrackerX;

#[mod_api::sunrise_mod]
impl Hooks for SeedcrackerX {
    fn register(&self, _registrar: &mut dyn Registrar, context: &RegistrationContext) {
        eprintln!("[seedcrackerx] register hook");
        let instance = context.instance_dir().and_then(|dir| dir.to_path_buf());
        if let Some(instance) = instance {
            let config_dir = instance.join("config");
            let _ = CONFIG.set(Mutex::new(config::Config::load(&config_dir)));
            let _ = CONFIG_DIR.set(config_dir);
        } else {
            let _ = CONFIG.set(Mutex::new(config::Config::default()));
        }

        let saved = CONFIG_DIR
            .get()
            .map(|dir| dir.join("SeedCrackerX saved structures.txt"))
            .unwrap_or_else(|| PathBuf::from("SeedCrackerX saved structures.txt"));
        match data::install(context) {
            Ok(data) => {
                engine::start(data, saved);
                eprintln!("[seedcrackerx] worldgen data installed");
            }
            Err(error) => {
                eprintln!("[seedcrackerx] {error}");
                engine::fail(format!("worldgen data unavailable: {error}"));
            }
        }
    }

    fn client_setup(&self, _host: &mut dyn ClientSetupContext, _event: &mut ClientSetupEvent) {}

    fn client_chunk_load(&self, host: &mut dyn ClientHost, event: &mut ClientChunkLoadEvent<'_>) {
        engine::observe(host, event.dimension, event.chunk);
    }

    fn chunk_load(&self, host: &mut dyn ServerHost, event: &mut ChunkLoadEvent<'_>) {
        engine::observe(host, event.dimension, event.chunk);
    }

    fn register_client_commands(
        &self,
        _host: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        eprintln!("[seedcrackerx] register_client_commands hook");
        commands::register(event);
        eprintln!(
            "[seedcrackerx] registered {} client commands",
            event.commands.len()
        );
    }

    fn submit_custom_geometry(
        &self,
        host: &dyn ClientHost,
        event: &mut SubmitCustomGeometryEvent<'_>,
    ) {
        render::submit(host, event);
    }
}

pub fn config_snapshot() -> config::Config {
    CONFIG
        .get_or_init(|| Mutex::new(config::Config::default()))
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

pub fn update_config(change: impl FnOnce(&mut config::Config)) -> config::Config {
    let (next, dir) = {
        let lock = CONFIG.get_or_init(|| Mutex::new(config::Config::default()));
        let mut config = lock.lock().unwrap_or_else(|poison| poison.into_inner());
        change(&mut config);
        (config.clone(), CONFIG_DIR.get().cloned())
    };
    if let Some(dir) = dir {
        if let Err(error) = next.save(&dir) {
            eprintln!("[seedcrackerx] config: {error}");
        }
    }
    next
}
