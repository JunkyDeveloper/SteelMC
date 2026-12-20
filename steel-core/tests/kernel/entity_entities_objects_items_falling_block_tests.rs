//! Falling block tests that need vanilla block behaviors.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{init_vanilla_registry, vanilla_blocks};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, BlockStateId, ChunkPos, Direction};

use steel_core::behavior::init_behaviors;
use steel_core::entity::entities::FallingBlockEntity;
use steel_core::entity::prelude::*;
use steel_core::test_support::{TestWorld, fresh_test_world, insert_ready_full_chunk};
use steel_core::world::World;

fn falling_test_world(key: &'static str) -> TestWorld {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_test_world(key);
    let world = &world_fixture.world;
    insert_ready_full_chunk(world, ChunkPos::new(0, 0));
    world_fixture
}

fn set_test_block(world: &Arc<World>, pos: BlockPos, state: BlockStateId) {
    assert!(world.set_block(pos, state, UpdateFlags::UPDATE_ALL));
}

fn tick_until_settled(entities: &[&Arc<FallingBlockEntity>]) {
    for _ in 0..240 {
        for &entity in entities {
            if entity.is_alive() {
                entity.set_old_position_to_current();
                entity.advance_tick_count();
                Arc::clone(entity).tick();
            }
        }
        if entities.iter().all(|entity| entity.is_removed()) {
            return;
        }
    }
    panic!("falling block entities did not settle within the test limit");
}

fn start_falling(
    world: &Arc<World>,
    pos: BlockPos,
    state: BlockStateId,
) -> Arc<FallingBlockEntity> {
    set_test_block(world, pos, state);
    FallingBlockEntity::fall(world, pos, state)
}

#[test]
fn concrete_powder_distinguishes_dry_side_water_and_fast_water_entry_landings() {
    let world_fixture = falling_test_world("concrete_powder_water_landings");
    let world = &world_fixture.world;
    let powder = vanilla_blocks::WHITE_CONCRETE_POWDER.default_state();

    let dry_ground = BlockPos::new(3, 64, 3);
    let side_ground = BlockPos::new(7, 64, 3);
    for ground in [dry_ground, side_ground] {
        set_test_block(world, ground, vanilla_blocks::STONE.default_state());
    }
    set_test_block(
        world,
        side_ground.above().relative(Direction::East),
        vanilla_blocks::WATER.default_state(),
    );
    set_test_block(
        world,
        BlockPos::new(11, 70, 3),
        vanilla_blocks::WATER.default_state(),
    );

    let dry = start_falling(world, BlockPos::new(3, 78, 3), powder);
    let beside_water = start_falling(world, BlockPos::new(7, 78, 3), powder);
    let enters_water = start_falling(world, BlockPos::new(11, 78, 3), powder);
    // Cross the floating one-block water source in one movement. Without the
    // vanilla fast-concrete raycast the entity ends below it and keeps falling.
    enters_water.set_velocity(DVec3::new(0.0, -8.0, 0.0));

    tick_until_settled(&[&dry, &beside_water, &enters_water]);

    assert_eq!(world.get_block_state(dry_ground.above()), powder);
    assert_eq!(
        world.get_block_state(side_ground.above()),
        vanilla_blocks::WHITE_CONCRETE.default_state()
    );
    assert_eq!(
        world.get_block_state(BlockPos::new(11, 70, 3)),
        vanilla_blocks::WHITE_CONCRETE.default_state()
    );
}
