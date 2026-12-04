//! `/seedcracker` client commands.

use crate::config::{Category, FeatureKind, RenderType};
use crate::engine;
use mod_api::text::{TextClick, TextStyle};
use mod_api::{
    ClientHost, Command, CommandArgumentValue, CommandInvocation, RegisterClientCommandsEvent, Text,
};

const DATABASE_URL: &str =
    "https://docs.google.com/spreadsheets/d/1tuQiE-0leW88em9OHbZnH-RFNhVqgoHhIt9WQbeqqWw/edit?usp=sharing";

pub fn register(event: &mut RegisterClientCommandsEvent<'_>) {
    event
        .commands
        .push(Command::new("seedcracker").executes_client(root));
    event
        .commands
        .push(Command::new("seedcracker render outlines [mode:word]").executes_client(render));
    event.commands.push(
        Command::new("seedcracker finder type <name:word> [state:word]")
            .executes_client(finder_type),
    );
    event.commands.push(
        Command::new("seedcracker finder category <name:word> [state:word]")
            .executes_client(finder_category),
    );
    event
        .commands
        .push(Command::new("seedcracker finder reload").executes_client(finder_reload));
    event
        .commands
        .push(Command::new("seedcracker data bits").executes_client(data_bits));
    event
        .commands
        .push(Command::new("seedcracker data clear").executes_client(data_clear));
    event
        .commands
        .push(Command::new("seedcracker data restore").executes_client(data_restore));
    event
        .commands
        .push(Command::new("seedcracker cracker [state:word]").executes_client(cracker));
    event.commands.push(
        Command::new("seedcracker cracker debug [state:word]").executes_client(cracker_debug),
    );
    event
        .commands
        .push(Command::new("seedcracker version").executes_client(version));
    event
        .commands
        .push(Command::new("seedcracker gui").executes_client(gui));
    event
        .commands
        .push(Command::new("seedcracker database").executes_client(database));
    event
        .commands
        .push(Command::new("seedcracker status").executes_client(status));
    event
        .commands
        .push(Command::new("seedcracker seeds").executes_client(seeds));
}

fn root(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    reply(host, "Error: please enter a valid seedcracker command");
    None
}

fn version(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    reply(
        host,
        format!(
            "SeedcrackerX {} for Minecraft {}",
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
        reply(
            host,
            format!("render outlines: {}", render_name(config.render)),
        );
        return Some(1);
    };
    let render = match mode.to_ascii_lowercase().as_str() {
        "off" => RenderType::Off,
        "on" => RenderType::On,
        "xray" => RenderType::Xray,
        _ => {
            reply(host, "render outlines must be off, on or xray");
            return None;
        }
    };
    crate::update_config(|config| config.render = render);
    reply(host, format!("render outlines: {}", render_name(render)));
    Some(1)
}

fn finder_type(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let Some(name) = word(invocation, "name") else {
        return None;
    };
    let Some(kind) = FeatureKind::parse(name) else {
        reply(host, format!("unknown finder {name}"));
        return None;
    };
    if let Some(state) = word(invocation, "state") {
        let Some(enabled) = parse_state(state) else {
            reply(host, "state must be ON or OFF");
            return None;
        };
        crate::update_config(|config| config.set_enabled(kind, enabled));
        reply(
            host,
            format!("{}: {}", kind.label(), if enabled { "ON" } else { "OFF" }),
        );
    } else {
        let config = crate::config_snapshot();
        reply(
            host,
            format!(
                "{}: {}",
                kind.label(),
                if config.is_enabled(kind) { "ON" } else { "OFF" }
            ),
        );
    }
    Some(1)
}

fn finder_category(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let Some(name) = word(invocation, "name") else {
        return None;
    };
    let Some(category) = parse_category(name) else {
        reply(host, format!("unknown finder category {name}"));
        return None;
    };
    let state = word(invocation, "state");
    if state.is_some() && parse_state(state.unwrap_or_default()).is_none() {
        reply(host, "state must be ON or OFF");
        return None;
    }
    if let Some(state) = state {
        let enabled = parse_state(state).unwrap_or(false);
        crate::update_config(|config| {
            for kind in FeatureKind::ALL {
                if kind.category() == category {
                    config.set_enabled(kind, enabled);
                }
            }
        });
    }
    let config = crate::config_snapshot();
    let text = FeatureKind::ALL
        .into_iter()
        .filter(|kind| kind.category() == category)
        .map(|kind| {
            format!(
                "{}: {}",
                kind.label(),
                if config.is_enabled(kind) { "ON" } else { "OFF" }
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    reply(host, text);
    Some(1)
}

fn finder_reload(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    let count = engine::reload(host);
    reply(
        host,
        format!("queued {count} loaded chunks for finder scanning"),
    );
    Some(1)
}

fn data_bits(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    let (structures, biomes, seeds) = engine::counts();
    reply(
        host,
        format!(
            "{} structure observations, {} biome observations, {} seeds",
            structures, biomes, seeds
        ),
    );
    Some(1)
}

fn data_clear(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    engine::clear();
    reply(host, "data cleared");
    Some(1)
}

fn data_restore(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    match engine::restore() {
        Ok(count) => {
            reply(host, format!("restored {count} structure observations"));
            Some(1)
        }
        Err(error) => {
            reply(host, error);
            None
        }
    }
}

fn cracker(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let state = word(invocation, "state");
    let enabled = match state {
        Some(state) => match parse_state(state) {
            Some(enabled) => enabled,
            None => {
                reply(host, "state must be ON or OFF");
                return None;
            }
        },
        None => !crate::config_snapshot().active,
    };
    crate::update_config(|config| config.active = enabled);
    reply(
        host,
        format!("cracker {}", if enabled { "enabled" } else { "disabled" }),
    );
    Some(1)
}

fn cracker_debug(host: &mut dyn ClientHost, invocation: &CommandInvocation) -> Option<i32> {
    let state = word(invocation, "state");
    let enabled = match state {
        Some(state) => match parse_state(state) {
            Some(enabled) => enabled,
            None => {
                reply(host, "state must be ON or OFF");
                return None;
            }
        },
        None => !crate::config_snapshot().debug,
    };
    crate::update_config(|config| config.debug = enabled);
    reply(
        host,
        format!(
            "cracker debug {}",
            if enabled { "enabled" } else { "disabled" }
        ),
    );
    Some(1)
}

fn seeds(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    let seeds = engine::seeds();
    if seeds.is_empty() {
        reply(host, "no structure seeds found yet");
    } else {
        let text = seeds
            .iter()
            .take(12)
            .map(|seed| seed.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        reply(host, format!("{} structure seeds: {text}", seeds.len()));
    }
    Some(1)
}

fn gui(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    reply(host, "the native config screen is not ported yet");
    Some(1)
}

fn database(host: &mut dyn ClientHost, _: &CommandInvocation) -> Option<i32> {
    let mut style = TextStyle::default();
    style.color = Some("aqua".to_owned());
    style.underlined = Some(true);
    style.click = Some(TextClick::OpenUrl(DATABASE_URL.to_owned()));
    let _ = host.chat_line(Text::literal(DATABASE_URL).with_style(style));
    Some(1)
}

fn render_name(render: RenderType) -> &'static str {
    match render {
        RenderType::Off => "OFF",
        RenderType::On => "ON",
        RenderType::Xray => "XRAY",
    }
}

fn parse_category(name: &str) -> Option<Category> {
    match name.to_ascii_uppercase().as_str() {
        "STRUCTURES" => Some(Category::Structures),
        "DECORATORS" => Some(Category::Decorators),
        "BIOMES" => Some(Category::Biomes),
        _ => None,
    }
}

fn parse_state(name: &str) -> Option<bool> {
    match name.to_ascii_uppercase().as_str() {
        "ON" => Some(true),
        "OFF" => Some(false),
        _ => None,
    }
}

fn word<'a>(invocation: &'a CommandInvocation, name: &str) -> Option<&'a str> {
    match invocation.argument(name)? {
        CommandArgumentValue::String(value) => Some(value),
        _ => None,
    }
}

fn reply(host: &mut dyn ClientHost, message: impl Into<String>) {
    let _ = host.chat_line(Text::literal(message));
}
