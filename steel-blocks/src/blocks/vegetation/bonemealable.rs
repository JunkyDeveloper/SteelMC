//! Bonemeal-related traits and helpers for block behaviors.

use std::sync::Arc;

use rand::{Rng, RngExt};

use steel_registry::blocks::block_state_ext::BlockStateExt;
use steel_utils::{BlockPos, BlockStateId, Direction, types::UpdateFlags};

use steel_kernel::behavior::BLOCK_BEHAVIORS;

use crate::blocks::vegetation::crop_block::CropLike;

use steel_kernel::world::{LevelReader, World};

pub use steel_kernel::behavior::{BonemealAction, Bonemealable};

/// Vanilla spreadable-neighbor target check.
pub fn has_spreadable_neighbor_pos(
    world: &dyn LevelReader,
    pos: BlockPos,
    block_to_place: BlockStateId,
) -> bool {
    get_spreadable_neighbor_pos(Direction::HORIZONTAL, world, pos, block_to_place).is_some()
}

/// Vanilla spreadable-neighbor target selection.
pub fn find_spreadable_neighbor_pos(
    world: &World,
    pos: BlockPos,
    block_to_place: BlockStateId,
) -> Option<BlockPos> {
    let mut directions = Direction::HORIZONTAL;
    shuffle_directions(&mut directions, &mut rand::rng());
    get_spreadable_neighbor_pos(directions, world, pos, block_to_place)
}

fn shuffle_directions(directions: &mut [Direction; 4], random: &mut impl Rng) {
    for i in (1..directions.len()).rev() {
        let j = random.random_range(0..=i);
        directions.swap(i, j);
    }
}

fn get_spreadable_neighbor_pos(
    directions: [Direction; 4],
    world: &dyn LevelReader,
    pos: BlockPos,
    block_to_place: BlockStateId,
) -> Option<BlockPos> {
    let behavior = BLOCK_BEHAVIORS.get_behavior_for_state(block_to_place)?;

    for direction in directions {
        let neighbor_pos = pos.relative(direction);
        if world.get_block_state(neighbor_pos).is_air()
            && behavior.can_survive(block_to_place, world, neighbor_pos)
        {
            return Some(neighbor_pos);
        }
    }

    None
}

/// Default Bonemeal implementation for all crops
pub(crate) trait CropBonemealExt: CropLike + Bonemealable {
    /// Default `perform_bonemeal` implementation for all crops
    fn default_perform_bonemeal(
        &self,
        state: BlockStateId,
        world: &Arc<World>,
        rng: &mut dyn Rng,
        pos: BlockPos,
    ) {
        let new_age = self
            .get_age(state)
            .saturating_add(self.get_bonemeal_age_increase(world, rng))
            .min(self.max_age());

        world.set_block(
            pos,
            self.get_state_for_age(new_age),
            UpdateFlags::UPDATE_ALL,
        );
    }
}

impl<T: CropLike + Bonemealable> CropBonemealExt for T {}
