//! Vanilla `AnvilBlock` statics.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, Direction, EnumProperty};
use steel_registry::vanilla_blocks;
use steel_utils::BlockStateId;

const FACING: &EnumProperty<Direction> = &BlockStateProperties::FACING;

/// Returns the next damage level block state for anvil `BlockStates`
#[must_use]
pub fn damage(state: BlockStateId) -> Option<BlockStateId> {
    let block = state.get_block();
    if block == &vanilla_blocks::ANVIL {
        Some(
            vanilla_blocks::CHIPPED_ANVIL
                .default_state()
                .copy_value(FACING, &state),
        )
    } else if block == &vanilla_blocks::CHIPPED_ANVIL {
        Some(
            vanilla_blocks::DAMAGED_ANVIL
                .default_state()
                .copy_value(FACING, &state),
        )
    } else {
        None
    }
}
