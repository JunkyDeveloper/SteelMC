//! Vanilla `BaseFireBlock` statics.

use steel_registry::vanilla_blocks;
use steel_utils::{BlockPos, BlockStateId};

use super::soul_fire;
use crate::world::LevelReader;

/// Selects soul fire or regular fire for `pos`, like vanilla `BaseFireBlock.getState`.
pub fn get_state(world: &dyn LevelReader, pos: BlockPos) -> BlockStateId {
    if soul_fire::can_survive_at(world, pos) {
        vanilla_blocks::SOUL_FIRE.default_state()
    } else {
        vanilla_blocks::FIRE.default_state()
    }
}
