//! Flip-graph search for matrix multiplication schemes over F2.
//!
//! * [`scheme`]: formats, F2 schemes, Brent-equation verification, text I/O
//!   (the ALENEX artifact format: `shape=MxNxP` plus `idx: hexA hexB hexC` lines).
//! * [`walk`]: reference CPU random walk (flips, reductions, plus transitions).
//! * [`rng`]: small deterministic PRNG (xoshiro256**), no external crates.

pub mod rng;
pub mod scheme;
pub mod walk;
