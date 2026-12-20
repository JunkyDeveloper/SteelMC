//! Vanilla `MultifaceBlock` and `MultifaceSpreader` statics shared with worldgen.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, BoolProperty};
use steel_registry::blocks::shapes::{self, SupportType, is_block_local_face_sturdy};
use steel_utils::{BlockPos, BlockStateId, Direction};

use crate::behavior::{BLOCK_BEHAVIORS, BlockCollisionContext};
use crate::world::LevelReader;

/// Returns the boolean face property of a multiface block for `direction`.
#[must_use]
pub const fn multiface_face_property(direction: Direction) -> &'static BoolProperty {
    match direction {
        Direction::Up => &BlockStateProperties::UP,
        Direction::Down => &BlockStateProperties::DOWN,
        Direction::North => &BlockStateProperties::NORTH,
        Direction::South => &BlockStateProperties::SOUTH,
        Direction::East => &BlockStateProperties::EAST,
        Direction::West => &BlockStateProperties::WEST,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// A block position and the face a multiface block would spread onto there.
pub struct MultifaceSpreadPos {
    /// Target block position.
    pub pos: BlockPos,
    /// Face of the target block to cover.
    pub face: Direction,
}

/// Vanilla `MultifaceSpreader.SpreadType`.
#[derive(Clone, Copy)]
pub enum MultifaceSpreadType {
    /// Another face of the same block.
    SamePosition,
    /// The same face of the neighbor in the spread direction.
    SamePlane,
    /// Around the edge onto the block diagonal to the start.
    WrapAround,
}

/// Vanilla `MultifaceSpreader.SpreadType.getSpreadPos`.
#[must_use]
pub fn multiface_spread_pos(
    pos: BlockPos,
    spread_direction: Direction,
    starting_face: Direction,
    spread_type: MultifaceSpreadType,
) -> MultifaceSpreadPos {
    match spread_type {
        MultifaceSpreadType::SamePosition => MultifaceSpreadPos {
            pos,
            face: spread_direction,
        },
        MultifaceSpreadType::SamePlane => MultifaceSpreadPos {
            pos: pos.relative(spread_direction),
            face: starting_face,
        },
        MultifaceSpreadType::WrapAround => MultifaceSpreadPos {
            pos: pos.relative(spread_direction).relative(starting_face),
            face: spread_direction.opposite(),
        },
    }
}

/// Returns whether a face of the multiface block at `pos` can attach to the
/// neighbour in `direction_to_neighbor`. The neighbour position is derived
/// here, so callers that already have it should use
/// [`can_attach_to_state`](can_attach_to_state).
pub fn can_attach_to(
    world: &dyn LevelReader,
    pos: BlockPos,
    direction_to_neighbor: Direction,
) -> bool {
    let neighbor_pos = pos.relative(direction_to_neighbor);
    let block_state = world.get_block_state(neighbor_pos);
    can_attach_to_state(world, direction_to_neighbor, neighbor_pos, block_state)
}

/// Returns whether `neighbor_state` has a full face pointing back at the
/// attaching block, checking the support shape before the collision shape.
pub fn can_attach_to_state(
    world: &dyn LevelReader,
    direction_to_neighbor: Direction,
    neighbor_pos: BlockPos,
    neighbor_state: BlockStateId,
) -> bool {
    let support_direction = direction_to_neighbor.opposite();
    if neighbor_state.get_block().config.dynamic_shape {
        let behavior = BLOCK_BEHAVIORS.get_behavior(neighbor_state.get_block());
        return is_block_local_face_sturdy(
            &behavior.get_block_support_boxes(neighbor_state, world, neighbor_pos),
            support_direction,
            SupportType::Full,
        ) || is_block_local_face_sturdy(
            &behavior.get_collision_boxes(
                neighbor_state,
                world,
                neighbor_pos,
                BlockCollisionContext::empty(),
            ),
            support_direction,
            SupportType::Full,
        );
    }

    shapes::is_offset_face_full(
        neighbor_state.get_support_shape_at(neighbor_pos),
        support_direction,
    ) || shapes::is_offset_face_full(
        neighbor_state.get_collision_shape_at(neighbor_pos),
        support_direction,
    )
}
