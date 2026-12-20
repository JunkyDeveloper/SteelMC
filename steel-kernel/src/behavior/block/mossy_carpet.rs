//! Vanilla `MossyCarpetBlock` statics shared with worldgen.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{
    BlockStateProperties, BoolProperty, Direction, EnumProperty, WallSide,
};
use steel_registry::vanilla_blocks;
use steel_utils::{BlockPos, BlockStateId};

use super::multiface;
use crate::world::LevelReader;

const BASE: &BoolProperty = &BlockStateProperties::BOTTOM;
const EAST_WALL: &EnumProperty<WallSide> = &BlockStateProperties::EAST_WALL;
const NORTH_WALL: &EnumProperty<WallSide> = &BlockStateProperties::NORTH_WALL;
const SOUTH_WALL: &EnumProperty<WallSide> = &BlockStateProperties::SOUTH_WALL;
const WEST_WALL: &EnumProperty<WallSide> = &BlockStateProperties::WEST_WALL;

/// Horizontal directions in vanilla's mossy-carpet side order.
pub const HORIZONTAL_DIRECTIONS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

/// Gets the wall property for the given direction.
pub const fn wall_property(direction: Direction) -> &'static EnumProperty<WallSide> {
    match direction {
        Direction::North => NORTH_WALL,
        Direction::East => EAST_WALL,
        Direction::South => SOUTH_WALL,
        Direction::West => WEST_WALL,
        Direction::Down | Direction::Up => {
            panic!("mossy carpet has no wall property for vertical direction")
        }
    }
}

/// Returns whether the block has any faces connected.
pub fn has_faces(state: BlockStateId) -> bool {
    if state.get_value(BASE) {
        return true;
    }

    for direction in HORIZONTAL_DIRECTIONS {
        let property = wall_property(direction);
        if state.get_value(property) != WallSide::None {
            return true;
        }
    }

    false
}

/// Returns whether the mossy carpet can support at the given face.
pub fn can_support_at_face(world: &dyn LevelReader, pos: BlockPos, direction: Direction) -> bool {
    direction != Direction::Up && multiface::can_attach_to(world, pos, direction)
}

/// Calculates the updated block state based on neighboring blocks.
pub fn updated_state(
    mut state: BlockStateId,
    world: &dyn LevelReader,
    pos: BlockPos,
    create_sides: bool,
) -> BlockStateId {
    let create_sides = create_sides || state.get_value(BASE);
    let mut above_state = None;
    let mut below_state = None;

    for direction in HORIZONTAL_DIRECTIONS {
        let property = wall_property(direction);
        let mut side = if can_support_at_face(world, pos, direction) {
            if create_sides {
                WallSide::Low
            } else {
                state.get_value(property)
            }
        } else {
            WallSide::None
        };

        if side == WallSide::Low {
            let above = *above_state.get_or_insert_with(|| world.get_block_state(pos.above()));
            if above.get_block() == &vanilla_blocks::PALE_MOSS_CARPET
                && above.get_value(property) != WallSide::None
                && !above.get_value(BASE)
            {
                side = WallSide::Tall;
            }

            if !state.get_value(BASE) {
                let below = *below_state.get_or_insert_with(|| world.get_block_state(pos.below()));
                if below.get_block() == &vanilla_blocks::PALE_MOSS_CARPET
                    && below.get_value(property) == WallSide::None
                {
                    side = WallSide::None;
                }
            }
        }

        state = state.set_value(property, side);
    }

    state
}
