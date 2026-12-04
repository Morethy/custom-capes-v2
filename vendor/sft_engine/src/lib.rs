//! Seed Finders Toolkit engine: bit-exact Minecraft world generation and parallel seed search.

// Loops and comparisons mirror the Java source on purpose (evaluation order, NaN behaviour).
#![allow(
    clippy::neg_cmp_op_on_partial_ord,
    clippy::manual_range_contains,
    clippy::needless_range_loop,
    clippy::manual_memcpy
)]

pub mod biome;
pub mod blocks;
pub mod carver;
pub mod chunk;
pub mod crack;
pub mod density;
pub mod feature;
pub mod fluid;
pub mod geode;
pub mod loot;
pub mod noise;
pub mod patch;
pub mod rng;
pub mod structure;
pub mod tree;
pub mod world;
