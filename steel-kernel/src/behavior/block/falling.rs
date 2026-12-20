//! Vanilla `FallingBlock` statics.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::vanilla_block_tags::BlockTag;
use steel_utils::BlockStateId;

use crate::behavior::BlockStateBehaviorExt as _;

/// Returns whether a falling block can pass through the given block state.
#[must_use]
pub fn is_free(state: BlockStateId) -> bool {
    let block = state.get_block();
    state.is_air() || block.has_tag(BlockTag::FIRE) || block.config.liquid || state.is_replaceable()
}
