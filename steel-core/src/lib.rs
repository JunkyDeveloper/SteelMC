//! # Steel Core
//!
//! The full Steel game library: the `steel-kernel` crate plus the vanilla content crates,
//! re-exported under one stable path set.

pub use steel_kernel::*;

// Content crates register through the kernel's distributed slices; linking them here
// makes every consumer of steel-core see the vanilla content.
use steel_commands as _;
