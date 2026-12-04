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
    "minecraft:chest",
    "minecraft:sandstone",
    "minecraft:sandstone_slab",
    "minecraft:birch_planks",
    "minecraft:snow_block",
    "minecraft:ice",
    "minecraft:tuff_bricks",
    "minecraft:end_gateway",
    "minecraft:emerald_ore",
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
    fn jigsaw_offset(self, x: i32, y: i32, z: i32, width: i32, depth: i32) -> [i32; 3] {
        let (layout_x, layout_z) = match self {
            Facing::North | Facing::South => (width, depth),
            Facing::East | Facing::West => (depth, width),
        };
        match self {
            Facing::North => [x, y, z],
            Facing::South => [layout_x - 1 - x, y, layout_z - 1 - z],
            Facing::East => [layout_x - 1 - z, y, x],
            Facing::West => [z, y, layout_z - 1 - x],
        }
    }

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

fn block_name<'a>(
    meta: &'a dyn BlockMetadata,
    snapshot: &ChunkSnapshot,
    pos: [i32; 3],
) -> Option<&'a str> {
    let [cx, cz] = snapshot.pos();
    let lx = pos[0] - cx * 16;
    let lz = pos[2] - cz * 16;
    if !(0..16).contains(&lx) || !(0..16).contains(&lz) {
        return None;
    }
    snapshot
        .block_state(lx as u8, pos[1], lz as u8)
        .and_then(|state| meta.name(state.block()).ok())
}

fn is_block(meta: &dyn BlockMetadata, snapshot: &ChunkSnapshot, pos: [i32; 3], name: &str) -> bool {
    block_name(meta, snapshot, pos).is_some_and(|block| block == name)
}

#[derive(Clone, Copy)]
enum Direction {
    North,
    South,
    East,
    West,
}

impl Direction {
    fn step(self) -> [i32; 2] {
        match self {
            Self::North => [0, -1],
            Self::South => [0, 1],
            Self::East => [1, 0],
            Self::West => [-1, 0],
        }
    }

    fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    fn counter_clockwise(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::West => Self::South,
            Self::South => Self::East,
            Self::East => Self::North,
        }
    }

    fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::East => Self::West,
            Self::West => Self::East,
        }
    }
}

fn step(pos: [i32; 3], direction: Direction, distance: i32) -> [i32; 3] {
    let [dx, dz] = direction.step();
    [pos[0] + dx * distance, pos[1], pos[2] + dz * distance]
}

fn shipwreck_origin(
    meta: &dyn BlockMetadata,
    snapshot: &ChunkSnapshot,
    chest: [i32; 3],
) -> Option<[i32; 3]> {
    let [cx, cz] = snapshot.pos();
    let lx = (chest[0] - cx * 16) as u8;
    let lz = (chest[2] - cz * 16) as u8;
    let state = snapshot.block_state(lx, chest[1], lz)?;
    if !matches!(state.property(meta, "type"), Ok(Some("single"))) {
        return None;
    }
    let chest_facing = match state.property(meta, "facing").ok()? {
        Some("north") => Direction::North,
        Some("south") => Direction::South,
        Some("east") => Direction::East,
        Some("west") => Direction::West,
        _ => return None,
    };

    let mut stairs = [0i32; 4];
    let mut total_stairs = 0i32;
    let mut trapdoors = [0i32; 4];
    let mut total_trapdoors = 0i32;
    for dy in -1..=2 {
        for dx in -1..=1 {
            for dz in -1..=1 {
                if dx == 0 && dy == 0 && dz == 0 {
                    continue;
                }
                let neighbor = [chest[0] + dx, chest[1] + dy, chest[2] + dz];
                let Some(name) = block_name(meta, snapshot, neighbor) else {
                    return None;
                };
                if name.ends_with("_stairs") {
                    stairs[(dy + 1) as usize] += 1;
                    total_stairs += 1;
                } else if name.ends_with("_trapdoor") {
                    trapdoors[(dy + 1) as usize] += 1;
                    total_trapdoors += 1;
                }
            }
        }
    }

    let mut chest_x = 4i32;
    let mut chest_y = 2i32;
    let mut chest_z = 0i32;
    let mut length = 16i32;
    let mut height = 9i32;
    let mut direction = chest_facing;

    if trapdoors[3] > 4 {
        chest_z = 9;
        height = 21;
        length = 28;
    } else if total_trapdoors == 0 && stairs[3] == 3 {
        if stairs[0] == 0 {
            chest_x = 2;
            chest_z = 12;
            direction = chest_facing.opposite();
        } else {
            chest_x = 3;
            chest_y = 5;
            chest_z = 17;
            length = 22;
            direction = chest_facing.clockwise();
        }
    } else if total_trapdoors == 0 {
        if stairs[0] == 4 {
            if total_stairs > 4 {
                chest_x = 6;
                chest_y = 4;
                chest_z = 12;
                direction = chest_facing.opposite();
            } else {
                chest_x = 6;
                chest_y = 3;
                chest_z = 8;
                length = 17;
                direction = chest_facing.opposite();
            }
        } else if stairs[0] == 3 && total_stairs > 5 {
            chest_x = 5;
            chest_z = 6;
            direction = chest_facing.counter_clockwise();
        } else if total_stairs == 3 && stairs[0] == 1 && stairs[2] == 1 && stairs[3] == 1 {
            chest_x = 3;
            chest_y = 5;
            chest_z = 17;
            length = 28;
            direction = chest_facing.clockwise();
        }

        let mut probe = chest;
        probe[1] -= chest_y;
        probe = step(probe, direction.clockwise(), chest_x - 4);
        probe = step(probe, direction, -chest_z - 1);
        if let Some(name) = block_name(meta, snapshot, probe) {
            if name.ends_with("_planks") || name.ends_with("_log") || name.ends_with("_wood") {
                if length == 17 {
                    chest_z += 11;
                    length += 11;
                } else {
                    chest_z += 12;
                    length += 12;
                }
                probe[1] += 10;
                if let Some(above) = block_name(meta, snapshot, probe) {
                    if above.ends_with("_log") {
                        height = 21;
                    }
                }
            }
        }
    } else if total_trapdoors == 2 && trapdoors[3] == 2 && stairs[3] == 3 {
        chest_z = 8;
        length = 24;
    } else if total_trapdoors == 2 && total_stairs == 4 && stairs[0] == 2 {
        chest_x = 5;
        chest_y = 3;
        chest_z = 8;
        length = 24;
    }

    if chest_z == 0 {
        return None;
    }

    let mut origin = chest;
    origin = step(origin, direction, 15 - chest_z);
    origin = step(origin, direction.clockwise(), chest_x - 4);
    origin = step(origin, direction, -15);
    origin = step(origin, direction.clockwise(), 4);

    let mut end = origin;
    end = step(end, direction, length - 1);
    end = step(end, direction.clockwise(), -8);
    let _ = height;
    let _ = end;

    let mut chunk_pos = chest;
    chunk_pos = step(chunk_pos, direction, 15 - chest_z);
    chunk_pos = step(chunk_pos, direction.clockwise(), chest_x - 4);
    chunk_pos[0] -= 4;
    chunk_pos[1] -= chest_y;
    chunk_pos[2] -= 15;
    (chunk_pos[0].rem_euclid(16) == 0 && chunk_pos[2].rem_euclid(16) == 0).then_some(chunk_pos)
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

        if config.buried_treasure.enabled {
            const HOLDERS: &[&str] = &[
                "minecraft:sandstone",
                "minecraft:stone",
                "minecraft:andesite",
                "minecraft:granite",
                "minecraft:diorite",
                "minecraft:coal_ore",
                "minecraft:iron_ore",
                "minecraft:gold_ore",
                "minecraft:gravel",
            ];
            for &pos in blocks.all("minecraft:chest") {
                if pos[0].rem_euclid(16) != 9 || pos[2].rem_euclid(16) != 9 {
                    continue;
                }
                let below = [pos[0], pos[1] - 1, pos[2]];
                if !HOLDERS
                    .iter()
                    .any(|name| is_block(meta, snapshot, below, name))
                {
                    continue;
                }
                let lx = (pos[0] - snapshot.pos()[0] * 16) as u8;
                let lz = (pos[2] - snapshot.pos()[1] * 16) as u8;
                if snapshot.block_state(lx, pos[1], lz).is_some_and(|state| {
                    matches!(state.property(meta, "waterlogged"), Ok(Some("true")))
                }) {
                    continue;
                }
                out.structures.push(StructureObs {
                    kind: FeatureKind::BuriedTreasure,
                    chunk: (pos[0] >> 4, pos[2] >> 4),
                    pos: [pos[0] & !15, pos[1], pos[2] & !15],
                });
            }
        }

        if config.shipwreck.enabled {
            for &chest in blocks.all("minecraft:chest") {
                if let Some(origin) = shipwreck_origin(meta, snapshot, chest) {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::Shipwreck,
                        chunk: (origin[0] >> 4, origin[2] >> 4),
                        pos: origin,
                    });
                }
            }
        }

        if config.desert_well.enabled {
            for &center in blocks.all("minecraft:sandstone") {
                let slabs = [
                    [center[0] - 1, center[1], center[2] - 1],
                    [center[0], center[1], center[2] - 1],
                    [center[0] + 1, center[1], center[2] - 1],
                    [center[0] - 1, center[1], center[2]],
                    [center[0] + 1, center[1], center[2]],
                    [center[0] - 1, center[1], center[2] + 1],
                    [center[0], center[1], center[2] + 1],
                    [center[0] + 1, center[1], center[2] + 1],
                ];
                if !slabs
                    .iter()
                    .all(|&p| blocks.has("minecraft:sandstone_slab", p))
                {
                    continue;
                }
                let origin = [center[0] - 2, center[1] - 5, center[2] - 2];
                let water = [origin[0] + 2, origin[1] + 1, origin[2] + 2];
                if !is_block(meta, snapshot, water, "minecraft:water") {
                    continue;
                }
                out.structures.push(StructureObs {
                    kind: FeatureKind::DesertWell,
                    chunk: (origin[0] >> 4, origin[2] >> 4),
                    pos: origin,
                });
            }
        }

        if config.outpost.enabled {
            for &corner in blocks.all("minecraft:birch_planks") {
                let origin = [corner[0] - 4, corner[1], corner[2] - 4];
                if !aligned(origin) {
                    continue;
                }
                let floor = (4..=10).all(|x| {
                    (4..=10).all(|z| {
                        blocks.has(
                            "minecraft:birch_planks",
                            [origin[0] + x, origin[1], origin[2] + z],
                        )
                    })
                });
                if !floor {
                    continue;
                }
                let chest = FACINGS.iter().any(|&facing| {
                    let offset = facing.jigsaw_offset(9, 14, 10, 15, 15);
                    blocks.has(
                        "minecraft:chest",
                        [
                            origin[0] + offset[0],
                            origin[1] + offset[1],
                            origin[2] + offset[2],
                        ],
                    )
                });
                if chest {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::Outpost,
                        chunk: (origin[0] >> 4, origin[2] >> 4),
                        pos: origin,
                    });
                }
            }
        }

        if config.igloo.enabled {
            for &table in blocks.all("minecraft:crafting_table") {
                let Some(origin) = infer_jigsaw(table, [1, 1, 5], 7, 8) else {
                    continue;
                };
                let snow = [
                    [2, 0, 0],
                    [0, 0, 3],
                    [4, 0, 0],
                    [6, 0, 3],
                    [2, 0, 7],
                    [4, 0, 7],
                ];
                if !FACINGS.into_iter().any(|facing| {
                    snow.iter().all(|&local| {
                        let offset = facing.jigsaw_offset(local[0], local[1], local[2], 7, 8);
                        blocks.has(
                            "minecraft:snow_block",
                            [
                                origin[0] + offset[0],
                                origin[1] + offset[1],
                                origin[2] + offset[2],
                            ],
                        )
                    }) && {
                        let offset = facing.jigsaw_offset(0, 1, 4, 7, 8);
                        blocks.has(
                            "minecraft:ice",
                            [
                                origin[0] + offset[0],
                                origin[1] + offset[1],
                                origin[2] + offset[2],
                            ],
                        )
                    }
                }) {
                    continue;
                }
                out.structures.push(StructureObs {
                    kind: FeatureKind::Igloo,
                    chunk: (origin[0] >> 4, origin[2] >> 4),
                    pos: origin,
                });
            }
        }

        if config.trial_chambers.enabled {
            let [cx, cz] = snapshot.pos();
            let origin_x = cx * 16;
            let origin_z = cz * 16;
            let min_y = snapshot.min_y();
            for y in min_y..min_y + snapshot.height() {
                let corners = [
                    [origin_x, y, origin_z],
                    [origin_x + 15, y, origin_z],
                    [origin_x, y, origin_z + 15],
                    [origin_x + 15, y + 1, origin_z + 15],
                    [origin_x + 7, y, origin_z + 7],
                ];
                if corners
                    .iter()
                    .all(|&p| blocks.has("minecraft:tuff_bricks", p))
                {
                    if (4..=11).all(|x| {
                        (4..=11).all(|z| {
                            blocks.has("minecraft:tuff_bricks", [origin_x + x, y, origin_z + z])
                        })
                    }) {
                        out.structures.push(StructureObs {
                            kind: FeatureKind::TrialChambers,
                            chunk: (cx, cz),
                            pos: [origin_x, y, origin_z],
                        });
                        break;
                    }
                }
            }
        }

        if config.emerald_ore.enabled {
            if let Some(pos) = blocks
                .all("minecraft:emerald_ore")
                .filter(|pos| (4..=32).contains(&pos[1]))
                .min()
            {
                out.structures.push(StructureObs {
                    kind: FeatureKind::EmeraldOre,
                    chunk: (pos[0] >> 4, pos[2] >> 4),
                    pos: *pos,
                });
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
    } else if dimension.contains("the_end") {
        if config.end_city.enabled {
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

        if config.end_gateway.enabled {
            for &pos in blocks.all("minecraft:end_gateway") {
                let mut y = pos[1];
                let mut height = 0;
                while y > snapshot.min_y() && height <= 10 {
                    y -= 1;
                    height += 1;
                    if is_block(meta, snapshot, [pos[0], y, pos[2]], "minecraft:end_stone") {
                        break;
                    }
                }
                if (4..=10).contains(&height) {
                    out.structures.push(StructureObs {
                        kind: FeatureKind::EndGateway,
                        chunk: (pos[0] >> 4, pos[2] >> 4),
                        pos,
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

fn infer_jigsaw(observed: [i32; 3], anchor: [i32; 3], width: i32, depth: i32) -> Option<[i32; 3]> {
    FACINGS.into_iter().find_map(|facing| {
        let offset = facing.jigsaw_offset(anchor[0], anchor[1], anchor[2], width, depth);
        let origin = [
            observed[0] - offset[0],
            observed[1] - offset[1],
            observed[2] - offset[2],
        ];
        aligned(origin).then_some(origin)
    })
}

fn aligned(origin: [i32; 3]) -> bool {
    origin[0].rem_euclid(16) == 0 && origin[2].rem_euclid(16) == 0
}

fn dedup(observations: &mut Vec<StructureObs>) {
    observations.sort();
    observations.dedup_by(|a, b| a.kind == b.kind && a.chunk == b.chunk);
}
