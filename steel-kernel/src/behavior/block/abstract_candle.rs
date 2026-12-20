//! Vanilla `AbstractCandleBlock` statics for lit candles and candle cakes.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, BoolProperty};
use steel_registry::vanilla_block_tags::BlockTag;
use steel_registry::{sound_events, vanilla_game_events};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, BlockStateId};

use crate::entity::Entity;
use crate::player::Player;
use crate::world::LevelAccessor;
use crate::world::game_event::GameEventContext;

const LIT_PROPERTY: &BoolProperty = &BlockStateProperties::LIT;

/// Checks whether the state is a lit candle or candle cake
#[must_use]
pub fn is_lit(state: steel_utils::BlockStateId) -> bool {
    let block = state.get_block();
    (block.has_tag(BlockTag::CANDLES) || block.has_tag(BlockTag::CANDLE_CAKES))
        && state.try_get_value(LIT_PROPERTY) == Some(true)
}

/// Extinguishes a candle or candle cake plays the sound and emits `BLOCK_CHANGE`
pub fn extinguish(
    player: Option<&Player>,
    state: steel_utils::BlockStateId,
    level: &(impl LevelAccessor + ?Sized),
    pos: BlockPos,
) {
    level.set_block_state(
        pos,
        state.set_value(LIT_PROPERTY, false),
        UpdateFlags::UPDATE_ALL_IMMEDIATE,
    );
    level.play_block_sound(&sound_events::BLOCK_CANDLE_EXTINGUISH, pos, 1.0, 1.0, None);
    level.game_event(
        &vanilla_game_events::BLOCK_CHANGE,
        pos,
        &GameEventContext::new(player.map(|player| player as &dyn Entity), None),
    );
}
