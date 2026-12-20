//! Vanilla `ChorusPlantBlock` statics shared with worldgen.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, BoolProperty};
use steel_registry::vanilla_block_tags::BlockTag;
use steel_registry::vanilla_blocks;
use steel_utils::{BlockPos, BlockStateId};

use crate::world::LevelReader;

const DOWN: &BoolProperty = &BlockStateProperties::DOWN;
const EAST: &BoolProperty = &BlockStateProperties::EAST;
const NORTH: &BoolProperty = &BlockStateProperties::NORTH;
const SOUTH: &BoolProperty = &BlockStateProperties::SOUTH;
const UP: &BoolProperty = &BlockStateProperties::UP;
const WEST: &BoolProperty = &BlockStateProperties::WEST;

#[must_use]
pub fn state_with_connections(
    world: &dyn LevelReader,
    pos: BlockPos,
    mut state: BlockStateId,
) -> BlockStateId {
    let down = world.get_block_state(pos.below());
    let up = world.get_block_state(pos.above());
    let north = world.get_block_state(pos.north());
    let east = world.get_block_state(pos.east());
    let south = world.get_block_state(pos.south());
    let west = world.get_block_state(pos.west());
    let block = state.get_block();

    state = state.set_value(
        DOWN,
        down.get_block() == block
            || down.get_block() == &vanilla_blocks::CHORUS_FLOWER
            || down.get_block().has_tag(BlockTag::SUPPORTS_CHORUS_PLANT),
    );
    state = state.set_value(
        UP,
        up.get_block() == block || up.get_block() == &vanilla_blocks::CHORUS_FLOWER,
    );
    state = state.set_value(
        NORTH,
        north.get_block() == block || north.get_block() == &vanilla_blocks::CHORUS_FLOWER,
    );
    state = state.set_value(
        EAST,
        east.get_block() == block || east.get_block() == &vanilla_blocks::CHORUS_FLOWER,
    );
    state = state.set_value(
        SOUTH,
        south.get_block() == block || south.get_block() == &vanilla_blocks::CHORUS_FLOWER,
    );
    state.set_value(
        WEST,
        west.get_block() == block || west.get_block() == &vanilla_blocks::CHORUS_FLOWER,
    )
}
