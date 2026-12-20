//! Vanilla `CampfireBlock` statics for lit campfires.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, BoolProperty};
use steel_registry::vanilla_block_tags::BlockTag;
use steel_registry::vanilla_game_events;
use steel_utils::{BlockPos, BlockStateId};

use crate::entity::Entity;
use crate::world::LevelAccessor;
use crate::world::game_event::GameEventContext;

const LIT: &BoolProperty = &BlockStateProperties::LIT;

/// Whether `state` is a lit campfire or soul campfire.
#[must_use]
pub fn is_lit_campfire(state: BlockStateId) -> bool {
    state.get_block().has_tag(BlockTag::CAMPFIRES) && state.try_get_value(LIT) == Some(true)
}

/// The shared part of putting out a campfire (shovels, water potions,
/// water flowing in).
pub fn douse(source: Option<&dyn Entity>, level: &dyn LevelAccessor, pos: BlockPos) {
    level.game_event(
        &vanilla_game_events::BLOCK_CHANGE,
        pos,
        &GameEventContext::new(source, None),
    );
}
