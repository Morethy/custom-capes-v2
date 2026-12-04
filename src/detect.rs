//! Finds SeedcrackerX's structure signatures and biome samples in a chunk snapshot.

use crate::config::{Config, FeatureKind};
use crate::model::{BiomeObs, Scan, StructureObs};
use mod_api::{BlockMetadata, ChunkSnapshot};
use std::collections::{HashMap, HashSet};

const NAMES: &[&str] = &[
    "minecraft:blue_terracotta",
    "minecraft:orange_terracotta",
    "minecraft:sticky_piston",
    "minecraft:chiseled_stone_bricks",
    "minecraft:tripwire_hook",
    "minecraft:cauldron",
    "minecraft:crafting_table",
    "minecraft:sea_lantern",
    "minecraft:prismarine_bricks",
    "minecraft:spawner",
    "minecraft:cobblestone",
    "minecraft:mossy_cobblestone",
    "minecraft:purpur_pillar",
    "minecraft:magenta_stained_glass",
    "minecraft:end_stone_bricks",
    "minecraft:purpur_block",
];

#[derive(Clone, Copy)]
enum Facing {
    North,
    South,
    East,
    West,
}

const FACINGS: [Facing; 4] = [Facing::North, Facing::South, Facing::East, Facing::West];

impl Facing {
    /// The `PieceFinder` position transform for a structure of `width` by `depth`.
    fn offset(self, x: i32, y: i32, z: i32, width: i32, depth: i32) -> [i32; 3] {
        let (max_x, max_z) = match self {
            Facing::North | Facing::South => (width - 1, depth - 1),
            Facing::East | Facing::West => (depth - 1, width - 1),
        };
        let tx = match self {
            Facing::North | Facing::South => x,
            Facing::West => max_x - z,
            Facing::East => z,
        };
        let tz = match self {
            Facing::North => max_z - z,
            Facing::South => z,
            Facing::West | Facing::East => x,
        };
        [tx, y, tz]
    }
}

struct Blocks {
    found: HashMap<&'static str, HashSet<[i32; 3]>>,
}

impl Blocks {
    fn has(&self, name: &str, pos: [i32; 3]) -> bool {
        self.found
            .get(name)
            .is_some_and(|positions| positions.contains(&pos))
    }

    fn all(&self, name: &str) -> impl Iterator<Item = &[i32; 3]> {
        self.found.get(name).into_iter().flatten()
    }
}

pub fn scan(
    meta: &dyn BlockMetadata,
    snapshot: &ChunkSnapshot,
    dimension: &str,
    config: &Config,
) -> Scan {
    let mut out = Scan::default();
    let overworld = dimension == "overworld" || dimension.ends_with(":overworld");

    if config.biome.enabled && overworld {
        let [cx, cz] = snapshot.pos();
        let mut seen = HashSet::new();
        for lx in [0u8, 4, 8, 12] {
            for lz in [0u8, 4, 8, 12] {
                let Some(biome) = snapshot.biome(lx, 0, lz) else {
                    continue;
                };
                if biome.path() == "the_void" {
                    continue;
                }
                let name = biome.to_string();
                if seen.insert(name.clone()) {
                    let x = cx * 16 + i32::from(lx);
                    let z = cz * 16 + i32::from(lz);
                    out.biomes.push(BiomeObs {
                        quart: (x >> 2, z >> 2),
                        biome: name,
                    });
                }
            }
        }
    }

    if !config.active {
        return out;
    }

    let wanted: HashSet<&str> = NAMES.iter().copied().collect();
    let mut blocks = Blocks {
        found: HashMap::new(),
    };
    for section_index in 0..snapshot.section_count() {
        let Some(section) = snapshot.section(section_index) else {
            continue;
        };
        if section.is_empty() {
            continue;
        }
        let sy = section.section_y();
        for ly in 0..16u8 {
            for lz in 0..16u8 {
                for lx in 0..16u8 {
                    let Some(state) = section.block_state(lx, ly, lz) else {
                        continue;
                    };
                    let Ok(name) = meta.name(state.block()) else {
                        continue;
                    };
                    let Some(&wanted_name) = wanted.get(name) else {
                        continue;
                    };
                    let pos = [
                        snapshot.pos()[0] * 16 + i32::from(lx),
                        sy * 16 + i32::from(ly),
                        snapshot.pos()[1] * 16 + i32::from(lz),
                    ];
                    blocks.found.entry(wanted_name).or_default().insert(pos);
                }
            }
        }
    }

    if overworld {
        if config.desert_temple.enabled {
            for &pos in blocks.all("minecraft:blue_terracotta") {
                let origin = [pos[0] - 10, pos[1], pos[2] - 10];
                if aligned(origin) {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::DesertTemple,
                        chunk: (origin[0] >> 4, origin[2] >> 4),
                        pos: origin,
                    });
                }
            }
        }

        if config.jungle_temple.enabled {
            detect_jungle(&blocks, &mut out);
        }

        if config.swamp_hut.enabled {
            for &pos in blocks.all("minecraft:cauldron") {
                if let Some(origin) = infer(pos, [4, 2, 6], 7, 9) {
                    let table = [origin[0] + 3, origin[1] + 2, origin[2] + 6];
                    if blocks.has("minecraft:crafting_table", table) {
                        out.structures.push(StructureObs {
                            kind: FeatureKind::SwampHut,
                            chunk: (origin[0] >> 4, origin[2] >> 4),
                            pos: origin,
                        });
                    }
                }
            }
        }

        if config.monument.enabled {
            for &pos in blocks.all("minecraft:sea_lantern") {
                if let Some(origin) = infer(pos, [2, 3, 2], 8, 8) {
                    let lanterns = [
                        [origin[0] + 2, origin[1] + 3, origin[2] + 2],
                        [origin[0] + 5, origin[1] + 3, origin[2] + 2],
                        [origin[0] + 2, origin[1] + 3, origin[2] + 5],
                        [origin[0] + 5, origin[1] + 3, origin[2] + 5],
                    ];
                    if lanterns
                        .iter()
                        .all(|&p| blocks.has("minecraft:sea_lantern", p))
                    {
                        out.structures.push(StructureObs {
                            kind: FeatureKind::Monument,
                            chunk: (origin[0] >> 4, origin[2] >> 4),
                            pos: origin,
                        });
                    }
                }
            }
        }

        if config.dungeon.enabled {
            for &pos in blocks.all("minecraft:spawner") {
                let mut floor = 0;
                for dx in -4..=4 {
                    for dz in -4..=4 {
                        let p = [pos[0] + dx, pos[1] - 1, pos[2] + dz];
                        if blocks.has("minecraft:cobblestone", p)
                            || blocks.has("minecraft:mossy_cobblestone", p)
                        {
                            floor += 1;
                        }
                    }
                }
                if floor >= 20 {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::Dungeon,
                        chunk: (pos[0] >> 4, pos[2] >> 4),
                        pos,
                    });
                }
            }
        }
    } else if dimension.contains("the_end") && config.end_city.enabled {
        for &pos in blocks.all("minecraft:magenta_stained_glass") {
            if let Some(origin) = infer_with_fix(pos, [0, 2, 2], 8, 8, [1, 1]) {
                let windows = [
                    [origin[0], origin[1] + 2, origin[2] + 2],
                    [origin[0], origin[1] + 2, origin[2] + 5],
                    [origin[0] + 7, origin[1] + 2, origin[2] + 2],
                    [origin[0] + 7, origin[1] + 2, origin[2] + 5],
                ];
                if windows
                    .iter()
                    .all(|&p| blocks.has("minecraft:magenta_stained_glass", p))
                {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::EndCity,
                        chunk: (origin[0] >> 4, origin[2] >> 4),
                        pos: origin,
                    });
                }
            }
        }
    }

    dedup(&mut out.structures);
    out
}

fn detect_jungle(blocks: &Blocks, out: &mut Scan) {
    const PISTONS: [[i32; 3]; 3] = [[9, -2, 8], [10, -2, 8], [10, -1, 8]];
    const EXTRA: [[i32; 3]; 6] = [
        [8, -2, 11],
        [9, -2, 11],
        [10, -2, 11],
        [1, -3, 8],
        [4, -3, 8],
        [7, -3, 1],
    ];
    for &pos in blocks.all("minecraft:sticky_piston") {
        for facing in FACINGS {
            for reference in PISTONS {
                let anchor = facing.offset(reference[0], reference[1], reference[2], 12, 15);
                let origin = [pos[0] - anchor[0], pos[1] - anchor[1], pos[2] - anchor[2]];
                if !aligned(origin) {
                    continue;
                }
                let pistons = PISTONS.iter().filter(|local| {
                    let at = facing.offset(local[0], local[1], local[2], 12, 15);
                    blocks.has(
                        "minecraft:sticky_piston",
                        [origin[0] + at[0], origin[1] + at[1], origin[2] + at[2]],
                    )
                });
                if pistons.count() != PISTONS.len() {
                    continue;
                }
                let extras = EXTRA.iter().filter(|local| {
                    let at = facing.offset(local[0], local[1], local[2], 12, 15);
                    let at = [origin[0] + at[0], origin[1] + at[1], origin[2] + at[2]];
                    blocks.has("minecraft:chiseled_stone_bricks", at)
                        || blocks.has("minecraft:tripwire_hook", at)
                });
                if extras.count() >= 2 {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::JungleTemple,
                        chunk: (origin[0] >> 4, origin[2] >> 4),
                        pos: origin,
                    });
                    return;
                }
            }
        }
    }
}

/// The origin of a structure whose local `anchor` produced the observed block.
fn infer(observed: [i32; 3], anchor: [i32; 3], width: i32, depth: i32) -> Option<[i32; 3]> {
    infer_with_fix(observed, anchor, width, depth, [0, 0])
}

/// Like [`infer`], adding the game's start offset for structures placed one block in.
fn infer_with_fix(
    observed: [i32; 3],
    anchor: [i32; 3],
    width: i32,
    depth: i32,
    fix: [i32; 2],
) -> Option<[i32; 3]> {
    for facing in FACINGS {
        let offset = facing.offset(anchor[0], anchor[1], anchor[2], width, depth);
        let origin = [
            observed[0] - offset[0] + fix[0],
            observed[1] - offset[1],
            observed[2] - offset[2] + fix[1],
        ];
        if aligned(origin) {
            return Some(origin);
        }
    }
    None
}

fn aligned(origin: [i32; 3]) -> bool {
    origin[0].rem_euclid(16) == 0 && origin[2].rem_euclid(16) == 0
}

fn dedup(observations: &mut Vec<StructureObs>) {
    observations.sort();
    observations.dedup_by(|a, b| a.kind == b.kind && a.chunk == b.chunk);
}
