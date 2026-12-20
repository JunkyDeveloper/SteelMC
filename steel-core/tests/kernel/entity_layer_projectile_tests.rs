//! Moved from `steel-kernel/src/entity/layer/projectile/tests.rs` tests; they need vanilla content.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, Tilt};
use steel_registry::{init_vanilla_registry, vanilla_blocks, vanilla_entities};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, ChunkPos, Direction};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::init_block_entities;
use steel_core::entity::entities::FireworkRocketEntity;
use steel_core::entity::prelude::*;
use steel_core::entity::projectile;
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};
use steel_core::world::ClipHitResult;

#[test]
fn base_block_hit_dispatches_vanilla_block_callbacks() {
    init_vanilla_registry();
    init_block_entities();
    init_behaviors();

    let fixture = fresh_test_world("projectile_block_callbacks");
    let world = &fixture.world;
    let pos = BlockPos::new(1_136, 64, 1_136);
    insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    let unlit = vanilla_blocks::CANDLE
        .default_state()
        .set_value(&BlockStateProperties::LIT, false);
    assert!(world.set_block(pos, unlit, UpdateFlags::UPDATE_ALL));

    let firework = FireworkRocketEntity::new(
        &vanilla_entities::FIREWORK_ROCKET,
        3,
        DVec3::new(1_136.5, 64.5, 1_136.5),
        Arc::downgrade(world),
    );
    let hit_block = |block_pos| {
        projectile::on_hit_block(
            &*firework,
            &ClipHitResult {
                location: firework.position(),
                direction: Direction::Up,
                block_pos,
                miss: false,
                inside: false,
                world_border_hit: false,
            },
        );
    };
    firework.set_remaining_fire_ticks(1);
    hit_block(pos);

    assert!(
        world
            .get_block_state(pos)
            .get_value(&BlockStateProperties::LIT)
    );

    let campfire_pos = pos.offset(1, 0, 0);
    let unlit_campfire = vanilla_blocks::CAMPFIRE
        .default_state()
        .set_value(&BlockStateProperties::LIT, false)
        .set_value(&BlockStateProperties::WATERLOGGED, false);
    assert!(world.set_block(campfire_pos, unlit_campfire, UpdateFlags::UPDATE_CLIENTS,));
    hit_block(campfire_pos);
    assert!(
        world
            .get_block_state(campfire_pos)
            .get_value(&BlockStateProperties::LIT)
    );

    let dripleaf_pos = pos.offset(2, 0, 0);
    assert!(world.set_block(
        dripleaf_pos,
        vanilla_blocks::BIG_DRIPLEAF.default_state(),
        UpdateFlags::UPDATE_CLIENTS,
    ));
    hit_block(dripleaf_pos);
    assert_eq!(
        world
            .get_block_state(dripleaf_pos)
            .get_value(&BlockStateProperties::TILT),
        Tilt::Full
    );

    let chorus_pos = pos.offset(3, 0, 0);
    assert!(world.set_block(
        chorus_pos,
        vanilla_blocks::CHORUS_FLOWER.default_state(),
        UpdateFlags::UPDATE_CLIENTS,
    ));
    hit_block(chorus_pos);
    assert!(world.get_block_state(chorus_pos).is_air());
}
