//! Vanilla `RespawnAnchorBlock` statics used when respawning at an anchor.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, IntProperty};
use steel_registry::vanilla_blocks;
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, BlockStateId};

use crate::entity::{Entity, dismount_helper};
use crate::world::World;

const CHARGES: &IntProperty = &BlockStateProperties::RESPAWN_ANCHOR_CHARGES;

#[must_use]
pub fn can_use_for_respawn(
    world: &World,
    pos: BlockPos,
    state: BlockStateId,
    forced: bool,
) -> bool {
    state.get_block() == &vanilla_blocks::RESPAWN_ANCHOR
        && (forced || state.get_value(CHARGES) > 0)
        && can_set_spawn(world, pos)
}

#[must_use]
pub const fn can_set_spawn(world: &World, _pos: BlockPos) -> bool {
    world.dimension_type.respawn_anchor_works
}

pub fn find_standup_position(
    world: &Arc<World>,
    entity: &dyn Entity,
    pos: BlockPos,
) -> Option<DVec3> {
    for (candidate, check_dangerous) in standup_search_candidates(pos) {
        if let Some(position) =
            dismount_helper::find_safe_dismount_location(world, entity, candidate, check_dangerous)
        {
            return Some(position);
        }
    }

    None
}

#[must_use]
pub fn consume_charge(world: &Arc<World>, pos: BlockPos, state: BlockStateId) -> bool {
    if world.get_block_state(pos) != state {
        return false;
    }
    let Some(state) = state_after_charge_consumed(state) else {
        return false;
    };
    world.set_block(pos, state, UpdateFlags::UPDATE_ALL)
}

#[must_use]
pub const fn should_consume_charge_after_respawn(
    forced: bool,
    consume_spawn_block: bool,
    found_standup_position: bool,
) -> bool {
    !forced && consume_spawn_block && found_standup_position
}

fn state_after_charge_consumed(state: BlockStateId) -> Option<BlockStateId> {
    if state.get_block() != &vanilla_blocks::RESPAWN_ANCHOR {
        return None;
    }
    let charges = state.get_value(CHARGES);
    (charges > 0).then(|| state.set_value(CHARGES, charges - 1))
}

fn standup_candidates(pos: BlockPos) -> impl Iterator<Item = BlockPos> {
    [pos, pos.below(), pos.above()]
        .into_iter()
        .flat_map(horizontal_standup_candidates)
        .chain([pos.above()])
}

fn standup_search_candidates(pos: BlockPos) -> impl Iterator<Item = (BlockPos, bool)> {
    [true, false].into_iter().flat_map(move |check_dangerous| {
        standup_candidates(pos).map(move |candidate| (candidate, check_dangerous))
    })
}

const fn horizontal_standup_candidates(pos: BlockPos) -> [BlockPos; 8] {
    [
        pos.north(),
        pos.west(),
        pos.south(),
        pos.east(),
        pos.north().west(),
        pos.north().east(),
        pos.south().west(),
        pos.south().east(),
    ]
}

#[cfg(test)]
mod tests {
    use steel_registry::blocks::block_state_ext::BlockStateExt;
    use steel_registry::{init_vanilla_registry, vanilla_blocks};

    use super::*;

    #[test]
    fn standup_candidates_match_vanilla_order() {
        let origin = BlockPos::new(10, 64, -20);
        let candidates = standup_candidates(origin).collect::<Vec<_>>();

        assert_eq!(
            candidates,
            vec![
                origin.north(),
                origin.west(),
                origin.south(),
                origin.east(),
                origin.north().west(),
                origin.north().east(),
                origin.south().west(),
                origin.south().east(),
                origin.below().north(),
                origin.below().west(),
                origin.below().south(),
                origin.below().east(),
                origin.below().north().west(),
                origin.below().north().east(),
                origin.below().south().west(),
                origin.below().south().east(),
                origin.above().north(),
                origin.above().west(),
                origin.above().south(),
                origin.above().east(),
                origin.above().north().west(),
                origin.above().north().east(),
                origin.above().south().west(),
                origin.above().south().east(),
                origin.above(),
            ]
        );
    }

    #[test]
    fn charge_consume_after_respawn_matches_vanilla_condition() {
        assert!(should_consume_charge_after_respawn(false, true, true,));
        assert!(!should_consume_charge_after_respawn(true, true, true,));
        assert!(!should_consume_charge_after_respawn(false, false, true,));
        assert!(!should_consume_charge_after_respawn(false, true, false,));
    }

    #[test]
    fn consumed_charge_state_decrements_exactly_once() {
        init_vanilla_registry();

        let charged = vanilla_blocks::RESPAWN_ANCHOR
            .default_state()
            .set_value(CHARGES, 2);
        let Some(depleted) = state_after_charge_consumed(charged) else {
            panic!("charged respawn anchor should produce a depleted state");
        };

        assert_eq!(depleted.get_value(CHARGES), 1);
        assert!(
            state_after_charge_consumed(vanilla_blocks::RESPAWN_ANCHOR.default_state()).is_none()
        );
        assert!(state_after_charge_consumed(vanilla_blocks::STONE.default_state()).is_none());
    }
}
