//! Wind charge tests that need vanilla block behaviors.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, BoolProperty};
use steel_registry::{init_vanilla_registry, vanilla_blocks, vanilla_entities};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, ChunkPos};

use steel_core::behavior::init_behaviors;
use steel_core::entity::entities::WindChargeEntity;
use steel_core::entity::prelude::*;
use steel_core::entity::{SharedEntity, next_entity_id};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};
use steel_core::world::LevelReader as _;

const OPEN: &BoolProperty = &BlockStateProperties::OPEN;

#[test]
fn burst_toggles_wind_openable_trapdoors_only() {
    init_vanilla_registry();
    init_behaviors();

    let fixture = fresh_test_world("wind_charge_trapdoors");
    let world = &fixture.world;
    insert_ready_full_chunk(world, ChunkPos::new(0, 0));
    assert!(world.set_block(
        BlockPos::new(8, 63, 8),
        vanilla_blocks::STONE.default_state(),
        UpdateFlags::UPDATE_NONE,
    ));
    let oak_pos = BlockPos::new(9, 64, 8);
    let iron_pos = BlockPos::new(7, 64, 8);
    for (pos, block) in [
        (oak_pos, &vanilla_blocks::OAK_TRAPDOOR),
        (iron_pos, &vanilla_blocks::IRON_TRAPDOOR),
    ] {
        assert!(world.set_block(pos, block.default_state(), UpdateFlags::UPDATE_NONE));
    }

    let charge = WindChargeEntity::new(
        &vanilla_entities::WIND_CHARGE,
        next_entity_id(),
        DVec3::new(8.5, 65.0, 8.5),
        Arc::downgrade(world),
    );
    charge.set_velocity(DVec3::new(0.0, -1.5, 0.0));
    world
        .try_add_entity(Arc::clone(&charge) as SharedEntity)
        .expect("wind charge should attach to the loaded chunk");

    charge.tick();

    assert!(charge.is_removed());
    assert!(world.get_block_state(oak_pos).get_value(OPEN));
    assert!(!world.get_block_state(iron_pos).get_value(OPEN));
}
