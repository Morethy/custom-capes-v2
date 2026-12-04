use crate::config::{FeatureKind, RenderType};
use crate::engine;
use crate::model::StructureObs;
use mod_api::{ClientHost, SubmitCustomGeometryEvent, WorldDepth, WorldLine};

const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 0),
    (4, 5),
    (5, 6),
    (6, 7),
    (7, 4),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

pub fn submit(host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
    let config = crate::config_snapshot();
    if config.render == RenderType::Off {
        return;
    }
    let dimension = event.view.camera.dimension.clone();
    let camera = event.view.camera.position;
    let render_distance = f64::from(host.graphics_options().render_distance) * 16.0 + 16.0;
    let max_distance = render_distance * render_distance + 32.0;
    let mut lines = Vec::new();
    for observation in engine::structures() {
        if !config.is_enabled(observation.kind) || !dimension_matches(observation.kind, &dimension)
        {
            continue;
        }
        let (min, max, color) = primary_box(&observation);
        push_if_visible(&mut lines, min, max, color, camera, max_distance);
        if let Some((min, max)) = marker_box(&observation) {
            push_if_visible(&mut lines, min, max, color, camera, max_distance);
        }
    }
    if !lines.is_empty() {
        let _ = event.draw.lines(&lines);
    }
}

fn dimension_matches(kind: FeatureKind, dimension: &str) -> bool {
    let dimension = dimension.strip_prefix("minecraft:").unwrap_or(dimension);
    match kind {
        FeatureKind::EndCity | FeatureKind::EndGateway | FeatureKind::EndPillars => {
            dimension.ends_with("the_end")
        }
        FeatureKind::WarpedFungus => dimension.ends_with("the_nether"),
        _ => !dimension.ends_with("the_end") && !dimension.ends_with("the_nether"),
    }
}

fn primary_box(observation: &StructureObs) -> ([f64; 3], [f64; 3], u32) {
    let pos = observation.pos;
    let (min, size) = match observation.kind {
        FeatureKind::DesertTemple => (pos, [21, 15, 21]),
        FeatureKind::JungleTemple => (pos, [12, 10, 15]),
        FeatureKind::SwampHut => (pos, [7, 7, 9]),
        FeatureKind::Monument => (pos, [8, 5, 8]),
        FeatureKind::Outpost => (pos, [15, 21, 15]),
        FeatureKind::TrialChambers => (pos, [19, 20, 19]),
        FeatureKind::Igloo => (pos, [7, 5, 8]),
        FeatureKind::EndCity => (pos, [8, 4, 8]),
        FeatureKind::EndGateway => (offset(pos, [-1, -2, -1]), [3, 5, 3]),
        FeatureKind::DesertWell => (offset(pos, [-2, -1, -2]), [5, 6, 5]),
        FeatureKind::BuriedTreasure
        | FeatureKind::Shipwreck
        | FeatureKind::Dungeon
        | FeatureKind::EmeraldOre
        | FeatureKind::EndPillars
        | FeatureKind::WarpedFungus
        | FeatureKind::Biome => (pos, [1, 1, 1]),
    };
    let (min, max) = bounds(min, size);
    (min, max, color(observation.kind))
}

fn marker_box(observation: &StructureObs) -> Option<([f64; 3], [f64; 3])> {
    match observation.kind {
        FeatureKind::DesertTemple
        | FeatureKind::JungleTemple
        | FeatureKind::SwampHut
        | FeatureKind::Monument
        | FeatureKind::Outpost
        | FeatureKind::TrialChambers
        | FeatureKind::Igloo
        | FeatureKind::Shipwreck => Some(bounds(
            [
                observation.chunk.0 * 16,
                observation.pos[1],
                observation.chunk.1 * 16,
            ],
            [1, 1, 1],
        )),
        FeatureKind::EndCity => Some(bounds(offset(observation.pos, [1, 0, 1]), [1, 1, 1])),
        FeatureKind::DesertWell => Some(bounds(observation.pos, [1, 1, 1])),
        _ => None,
    }
}

fn color(kind: FeatureKind) -> u32 {
    match kind {
        FeatureKind::BuriedTreasure => 0xFFFF_FF00,
        FeatureKind::DesertTemple | FeatureKind::JungleTemple | FeatureKind::SwampHut => {
            0xFFFF_00FF
        }
        FeatureKind::EndCity => 0xFF99_0099,
        FeatureKind::Monument => 0xFF00_00FF,
        FeatureKind::Shipwreck => 0xFF00_FFFF,
        FeatureKind::Outpost | FeatureKind::TrialChambers => 0xFFAA_5403,
        FeatureKind::Igloo => 0xFFB0_CFFC,
        FeatureKind::EndGateway => 0xFF66_66D2,
        FeatureKind::Dungeon => 0xFFFF_0000,
        FeatureKind::EmeraldOre => 0xFF00_FF00,
        FeatureKind::DesertWell => 0xFF80_80FF,
        FeatureKind::EndPillars => 0xFF80_0080,
        FeatureKind::WarpedFungus => 0xFFFF_1E00,
        FeatureKind::Biome => 0xFF33_CC80,
    }
}

fn offset(pos: [i32; 3], by: [i32; 3]) -> [i32; 3] {
    [pos[0] + by[0], pos[1] + by[1], pos[2] + by[2]]
}

fn bounds(min: [i32; 3], size: [i32; 3]) -> ([f64; 3], [f64; 3]) {
    (
        [f64::from(min[0]), f64::from(min[1]), f64::from(min[2])],
        [
            f64::from(min[0] + size[0]),
            f64::from(min[1] + size[1]),
            f64::from(min[2] + size[2]),
        ],
    )
}

fn push_if_visible(
    lines: &mut Vec<WorldLine>,
    min: [f64; 3],
    max: [f64; 3],
    color: u32,
    camera: [f64; 3],
    max_distance: f64,
) {
    let center_x = (min[0] + max[0]) * 0.5;
    let center_z = (min[2] + max[2]) * 0.5;
    let dx = center_x - camera[0];
    let dz = center_z - camera[2];
    if dx * dx + dz * dz > max_distance {
        return;
    }
    let corners = [
        [min[0], min[1], min[2]],
        [max[0], min[1], min[2]],
        [max[0], min[1], max[2]],
        [min[0], min[1], max[2]],
        [min[0], max[1], min[2]],
        [max[0], max[1], min[2]],
        [max[0], max[1], max[2]],
        [min[0], max[1], max[2]],
    ];
    for (a, b) in EDGES {
        lines.push(WorldLine::new(
            corners[a],
            corners[b],
            color,
            2.0,
            WorldDepth::ThroughWalls,
        ));
    }
}
