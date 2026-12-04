//! `/seedcracker` client commands.

use crate::config::{FeatureKind, RenderType};
use crate::engine;
use mod_api::{
    ClientHost, Command, CommandArgumentValue, CommandInvocation, RegisterClientCommandsEvent, Text,
};

pub fn register(event: &mut RegisterClientCommandsEvent<'_>) {
    event
        .commands
        .push(Command::new("seedcracker version").executes_client(version));
    event
        .commands
        .push(Command::new("seedcracker status").executes_client(status));
    event
        .commands
        .push(Command::new("seedcracker render [mode:word]").executes_client(render));
    event.commands.push(
        Command::new("seedcracker finder [name:word] [enabled:boolean]").executes_client(finder),
    );
    event.commands.push(
        Command::new("seedcracker cracker [action:word] [enabled:boolean]")
            .executes_client(cracker),
    );
    event
        .commands
        .push(Command::new("seedcracker data [action:word]").executes_client(data));
    event
        .commands
        .push(Command::new("seedcracker crack").executes_client(crack));
    event
        .commands
        .push(Command::new("seedcracker seeds").executes_client(seeds));
    event
        .commands
        .push(Command::new("seedcracker gui").executes_client(gui));
    event
        .commands
        .push(Command::new("seedcracker database [enabled:boolean]").executes_client(database));
}

fn version(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    reply(
        host,
        format!(
            "SeedcrackerX {} for Starling 0.2 (Minecraft {})",
            crate::MOD_VERSION,
            crate::config::VERSION
        ),
    );
    Some(1)
}

fn status(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    let (structures, biomes, seeds) = engine::counts();
    reply(
        host,
        format!(
            "{} | {} structures, {} biomes, {} seeds",
            engine::status(),
            structures,
            biomes,
            seeds
        ),
    );
    Some(1)
}

fn render(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let Some(mode) = word(invocation, "mode") else {
        let config = crate::config_snapshot();
        reply(host, format!("render: {:?}", config.render));
        return Some(1);
    };
    let render = match mode {
        "off" => RenderType::Off,
        "on" => RenderType::On,
        "xray" => RenderType::Xray,
        _ => {
            reply(host, "render must be off, on or xray");
            return None;
        }
    };
    crate::update_config(|config| config.render = render);
    reply(host, format!("render: {mode}"));
    Some(1)
}

fn finder(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let Some(name) = word(invocation, "name") else {
        let config = crate::config_snapshot();
        let text = FeatureKind::ALL
            .into_iter()
            .map(|kind| {
                format!(
                    "{}={}",
                    kind.key(),
                    if config.is_enabled(kind) { "on" } else { "off" }
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        reply(host, text);
        return Some(1);
    };
    let Some(kind) = FeatureKind::parse(name) else {
        reply(host, format!("unknown finder {name}"));
        return None;
    };
    let requested = boolean(invocation, "enabled");
    let mut enabled = false;
    crate::update_config(|config| {
        enabled = requested.unwrap_or(!config.is_enabled(kind));
        config.set_enabled(kind, enabled);
    });
    reply(
        host,
        format!("{}: {}", kind.label(), if enabled { "on" } else { "off" }),
    );
    Some(1)
}

fn cracker(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let action = word(invocation, "action");
    let requested = boolean(invocation, "enabled");
    match action {
        None => {
            let config = crate::config_snapshot();
            reply(
                host,
                format!("cracker active={}, debug={}", config.active, config.debug),
            );
            Some(1)
        }
        Some("on") | Some("off") => {
            let enabled = action == Some("on");
            crate::update_config(|config| config.active = enabled);
            reply(
                host,
                format!("cracker: {}", if enabled { "on" } else { "off" }),
            );
            Some(1)
        }
        Some("toggle") => {
            let mut enabled = false;
            crate::update_config(|config| {
                config.active = !config.active;
                enabled = config.active;
            });
            reply(
                host,
                format!("cracker: {}", if enabled { "on" } else { "off" }),
            );
            Some(1)
        }
        Some("debug") => {
            let enabled = requested.unwrap_or_else(|| !crate::config_snapshot().debug);
            crate::update_config(|config| config.debug = enabled);
            reply(
                host,
                format!("cracker debug: {}", if enabled { "on" } else { "off" }),
            );
            Some(1)
        }
        Some(other) => {
            reply(host, format!("unknown cracker action {other}"));
            None
        }
    }
}

fn data(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    match word(invocation, "action") {
        None | Some("bits") => {
            let (structures, biomes, _) = engine::counts();
            reply(
                host,
                format!("{structures} structure observations, {biomes} biomes"),
            );
            Some(1)
        }
        Some("clear") => {
            engine::clear();
            reply(host, "data cleared");
            Some(1)
        }
        Some("restore") => {
            reply(host, "no stored data to restore");
            Some(1)
        }
        Some(other) => {
            reply(host, format!("unknown data action {other}"));
            None
        }
    }
}

fn crack(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    engine::request_search();
    reply(host, "cracking structure seeds...");
    Some(1)
}

fn seeds(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    let seeds = engine::seeds();
    if seeds.is_empty() {
        reply(host, "no seeds found yet");
    } else {
        let text = seeds
            .iter()
            .take(12)
            .map(|seed| seed.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        reply(host, format!("{} seeds: {text}", seeds.len()));
    }
    Some(1)
}

fn gui(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    reply(host, "the native config screen is not ported yet");
    Some(1)
}

fn database(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let requested = boolean(invocation, "enabled");
    let mut enabled = false;
    if let Some(enabled) = requested {
        crate::update_config(|config| config.database_submits = enabled);
    }
    let config = crate::config_snapshot();
    enabled = config.database_submits;
    reply(
        host,
        format!("database submits: {}", if enabled { "on" } else { "off" }),
    );
    Some(1)
}

fn word<'a>(invocation: &'a CommandInvocation, name: &str) -> Option<&'a str> {
    match invocation.argument(name)? {
        CommandArgumentValue::String(value) => Some(value),
        _ => None,
    }
}

fn boolean(invocation: &CommandInvocation, name: &str) -> Option<bool> {
    match invocation.argument(name)? {
        CommandArgumentValue::Boolean(value) => Some(*value),
        _ => None,
    }
}

fn reply(host: &mut dyn ClientHost, message: impl Into<String>) {
    let _ = host.chat_line(Text::literal(message));
}
