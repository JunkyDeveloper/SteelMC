use std::sync::Arc;

use rand::Rng;

use steel_macros::block_behavior;
use steel_registry::blocks::BlockRef;
use steel_registry::blocks::block_state_ext::BlockStateExt;
use steel_registry::blocks::properties::{
    BlockStateProperties, BoolProperty, Direction, EnumProperty, WallSide,
};
use steel_registry::vanilla_blocks;
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, BlockStateId};

use crate::blocks::MultifaceBlock;
use crate::blocks::vegetation::bonemealable::Bonemealable;
use steel_kernel::behavior::BlockPlaceContext;
use steel_kernel::behavior::PlacementSource;
use steel_kernel::behavior::block::BlockBehavior;
use steel_kernel::behavior::block::mossy_carpet;
use steel_kernel::world::{LevelReader, ScheduledTickAccess, World};

/// Vanilla `MossyCarpetBlock` survival and side state updates.
#[block_behavior]
pub struct MossyCarpetBlock {
    block: BlockRef,
}

const BASE: &BoolProperty = &BlockStateProperties::BOTTOM;
const EAST_WALL: &EnumProperty<WallSide> = &BlockStateProperties::EAST_WALL;
const NORTH_WALL: &EnumProperty<WallSide> = &BlockStateProperties::NORTH_WALL;
const SOUTH_WALL: &EnumProperty<WallSide> = &BlockStateProperties::SOUTH_WALL;
const WEST_WALL: &EnumProperty<WallSide> = &BlockStateProperties::WEST_WALL;

impl MossyCarpetBlock {
    /// Creates a new mossy-carpet block behavior.
    #[must_use]
    pub const fn new(block: BlockRef) -> Self {
        Self { block }
    }

    fn create_topper_with_side_chance(
        world: &dyn LevelReader,
        pos: BlockPos,
        side_survival_test: bool,
    ) -> BlockStateId {
        let above = pos.above();
        let above_previous_state = world.get_block_state(above);
        let is_mossy_carpet_above =
            above_previous_state.get_block() == &vanilla_blocks::PALE_MOSS_CARPET;
        if (!is_mossy_carpet_above || !above_previous_state.get_value(BASE))
            && (is_mossy_carpet_above || above_previous_state.is_replaceable())
        {
            let no_carpet_base_state = &vanilla_blocks::PALE_MOSS_CARPET
                .default_state()
                .set_value(BASE, false);
            let mut above_state =
                mossy_carpet::updated_state(*no_carpet_base_state, world, pos.above(), true);

            for dir in Direction::HORIZONTAL {
                let property = mossy_carpet::wall_property(dir);
                if above_state.get_value(property) != WallSide::None && !side_survival_test {
                    above_state = above_state.set_value(property, WallSide::None);
                }
            }

            if mossy_carpet::has_faces(above_state) && above_state != above_previous_state {
                return above_state;
            }
            return vanilla_blocks::AIR.default_state();
        }
        vanilla_blocks::AIR.default_state()
    }
}

impl BlockBehavior for MossyCarpetBlock {
    fn update_shape(
        &self,
        state: BlockStateId,
        world: &dyn ScheduledTickAccess,
        pos: BlockPos,
        _direction: Direction,
        _neighbor_pos: BlockPos,
        _neighbor_state: BlockStateId,
    ) -> BlockStateId {
        if !self.can_survive(state, world, pos) {
            return vanilla_blocks::AIR.default_state();
        }

        let updated = mossy_carpet::updated_state(state, world, pos, false);
        if mossy_carpet::has_faces(updated) {
            updated
        } else {
            vanilla_blocks::AIR.default_state()
        }
    }

    fn can_survive(&self, state: BlockStateId, world: &dyn LevelReader, pos: BlockPos) -> bool {
        if state.get_value(BASE) {
            !world.get_block_state(pos.below()).is_air()
        } else {
            let below = world.get_block_state(pos.below());
            below.get_block() == self.block && below.get_value(BASE)
        }
    }

    fn get_state_for_placement(&self, context: &BlockPlaceContext<'_>) -> Option<BlockStateId> {
        let state = mossy_carpet::updated_state(
            self.block.default_state(),
            context.world,
            context.place_pos(),
            true,
        );
        (self.can_survive(state, context.world, context.place_pos())
            && mossy_carpet::has_faces(state))
        .then_some(state)
    }

    fn set_placed_by(
        &self,
        _state: BlockStateId,
        world: &Arc<World>,
        pos: BlockPos,
        _source: &PlacementSource<'_>,
    ) {
        let random = rand::random::<bool>();
        let topper = Self::create_topper_with_side_chance(world, pos, random);
        if !topper.is_air() {
            world.set_block(pos.above(), topper, UpdateFlags::UPDATE_ALL);
        }
    }

    fn as_bonemealable(&self) -> Option<&dyn Bonemealable> {
        Some(self)
    }
}

impl Bonemealable for MossyCarpetBlock {
    fn is_valid_bonemeal_target(
        &self,
        state: BlockStateId,
        world: &dyn LevelReader,
        pos: BlockPos,
    ) -> bool {
        state.get_value(BASE) && !Self::create_topper_with_side_chance(world, pos, true).is_air()
    }

    fn perform_bonemeal(
        &self,
        _state: BlockStateId,
        world: &Arc<World>,
        _rng: &mut dyn Rng,
        pos: BlockPos,
    ) {
        let topper = Self::create_topper_with_side_chance(world, pos, true);
        if !topper.is_air() {
            world.set_block(pos.above(), topper, UpdateFlags::UPDATE_ALL);
        }
    }
}

#[cfg(test)]
mod tests {
    use steel_registry::init_vanilla_registry;

    use super::*;
    use steel_kernel::behavior::init_behaviors;
    use steel_kernel::test_support::TestLevel;

    #[test]
    fn updated_state_walls_up_against_the_supporting_block() {
        init_vanilla_registry();
        init_behaviors();

        let pos = BlockPos::new(0, 64, 0);
        let level =
            TestLevel::default().with_block(pos.north(), vanilla_blocks::STONE.default_state());

        let updated = mossy_carpet::updated_state(
            vanilla_blocks::PALE_MOSS_CARPET.default_state(),
            &level,
            pos,
            true,
        );

        assert_eq!(updated.get_value(NORTH_WALL), WallSide::Low);
        assert_eq!(updated.get_value(SOUTH_WALL), WallSide::None);
    }
}
