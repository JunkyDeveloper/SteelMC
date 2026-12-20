//! Vanilla `SoulFireBlock` statics.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::vanilla_block_tags::BlockTag;
use steel_utils::BlockPos;

use crate::world::LevelReader;

/// Returns whether soul fire can stand on the block below `pos`.
pub fn can_survive_at(world: &dyn LevelReader, pos: BlockPos) -> bool {
    let block_below = world.get_block_state(pos.below()).get_block();
    block_below.has_tag(BlockTag::SOUL_FIRE_BASE_BLOCKS)
}
