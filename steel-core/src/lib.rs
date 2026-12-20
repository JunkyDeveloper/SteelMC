//! # Steel Core
//!
//! The full Steel game library: the `steel-kernel` crate plus the vanilla content crates,
//! re-exported under one stable path set.

pub use steel_kernel::*;
// Content crates register through the kernel's distributed slices; linking them here
// makes every consumer of steel-core see the vanilla content.
use steel_commands as _;

/// Block and item behaviors: the kernel interfaces plus the vanilla implementations.
pub mod behavior {
    pub use steel_blocks::items::{
        BlockItem, BucketItem, DoubleHighBlockItem, EnderEyeItem, HangingSignItem,
        ScaffoldingBlockItem, ShieldItem, SolidBucketItem, StandingAndWallBlockItem,
    };
    pub use steel_blocks::{
        block_behaviors, blocks, candle_cakes, item_behaviors, items, skull_types, waxables,
        weathering,
    };
    pub use steel_kernel::behavior::*;
}

/// Block entities: the kernel interfaces plus the vanilla implementations.
pub mod block_entity {
    pub use steel_blocks::block_entities as entities;
    pub use steel_kernel::block_entity::*;
}

#[cfg(test)]
mod tests {
    use steel_kernel::behavior::{BLOCK_BEHAVIOR_REGISTRARS, ITEM_BEHAVIOR_REGISTRARS};
    use steel_kernel::block_entity::BLOCK_ENTITY_REGISTRARS;

    /// Guards against the linker dropping a content crate's registrars.
    #[test]
    fn content_registrars_are_linked() {
        assert!(!BLOCK_BEHAVIOR_REGISTRARS.is_empty());
        assert!(!ITEM_BEHAVIOR_REGISTRARS.is_empty());
        assert!(!BLOCK_ENTITY_REGISTRARS.is_empty());
    }
}
