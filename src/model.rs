//! Observations made from client chunks.

pub use crate::config::FeatureKind;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StructureObs {
    pub kind: FeatureKind,
    pub chunk: (i32, i32),
    pub pos: [i32; 3],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BiomeObs {
    /// Biome quart coordinates (`block >> 2`), as the game's noise biome lookup uses.
    pub quart: (i32, i32),
    pub biome: String,
}

#[derive(Default)]
pub struct Scan {
    pub structures: Vec<StructureObs>,
    pub biomes: Vec<BiomeObs>,
}

impl Scan {
    pub fn is_empty(&self) -> bool {
        self.structures.is_empty() && self.biomes.is_empty()
    }
}
