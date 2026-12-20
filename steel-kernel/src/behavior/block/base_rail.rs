//! Vanilla `BaseRailBlock` statics.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::vanilla_block_tags::BlockTag;
use steel_utils::BlockStateId;

use crate::behavior::BLOCK_BEHAVIORS;

#[must_use]
pub fn is_rail_state(state: BlockStateId) -> bool {
    let block = state.get_block();
    block.has_tag(BlockTag::RAILS) && BLOCK_BEHAVIORS.get_behavior(block).as_rail().is_some()
}
