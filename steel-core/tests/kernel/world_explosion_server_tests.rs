//! Explosion tests that need vanilla block behaviors and block entities.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{AttachFace, BlockStateProperties, PistonType};
use steel_registry::{init_vanilla_registry, vanilla_blocks, vanilla_entities};
use steel_utils::types::{ExplosionInteraction, UpdateFlags};
use steel_utils::{BlockPos, ChunkPos, Direction, WorldAabb};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::entities::PistonMovingBlockEntity;
use steel_core::block_entity::{SharedBlockEntity, init_block_entities};
use steel_core::entity::entities::ItemEntity;
use steel_core::entity::next_entity_id;
use steel_core::entity::prelude::*;
use steel_core::test_support::{TestWorld, fresh_test_world, insert_ready_full_chunk};
use steel_core::world::explosion::{ExplosionExposureProbe, exposure_is_descending};
use steel_core::world::{ExplosionOptions, World};

const TEST_BLOCK_BOTTOM_CENTER: DVec3 = DVec3::new(0.5, 64.0, 0.5);
const TEST_BLOCK_CENTER: DVec3 = DVec3::new(0.5, 64.5, 0.5);
const TEST_LOW_EXPLOSION_CENTER: DVec3 = DVec3::new(0.5, 64.125, 0.5);
const TEST_WALL_POS: BlockPos = BlockPos::new(1, 64, 0);
const NEAR_EXPOSURE_TARGET_DISTANCE: f64 = 2.0;
const ENTITY_EFFECT_TEST_RADIUS: f32 = 2.0;
/// Corners of the statically clear region the explosion's exposure raycast caches.
const CLEAR_GRID_MIN: BlockPos = BlockPos::new(0, 63, 0);
const CLEAR_GRID_MAX: BlockPos = BlockPos::new(3, 66, 1);

fn ready_world(key: &'static str) -> TestWorld {
    init_vanilla_registry();
    init_behaviors();
    let fixture = fresh_test_world(key);
    insert_ready_full_chunk(&fixture.world, ChunkPos::new(0, 0));
    fixture
}

fn item_entity(world: &Arc<World>, position: DVec3) -> Arc<ItemEntity> {
    ItemEntity::new(
        &vanilla_entities::ITEM,
        next_entity_id(),
        position,
        Arc::downgrade(world),
    )
}

#[test]
fn moving_piston_exposure_uses_live_block_entities() {
    let fixture = ready_world("moving_piston_explosion_exposure");
    let world = &fixture.world;
    init_block_entities();
    let moving_state = vanilla_blocks::MOVING_PISTON
        .default_state()
        .set_value(&BlockStateProperties::FACING, Direction::East)
        .set_value(&BlockStateProperties::PISTON_TYPE, PistonType::Normal);
    let moved_state = vanilla_blocks::PISTON
        .default_state()
        .set_value(&BlockStateProperties::FACING, Direction::East)
        .set_value(&BlockStateProperties::EXTENDED, true);
    assert!(world.set_block(TEST_WALL_POS, moving_state, UpdateFlags::UPDATE_NONE));
    let block_entity: SharedBlockEntity = Arc::new(PistonMovingBlockEntity::new_moving(
        Arc::downgrade(world),
        TEST_WALL_POS,
        moving_state,
        moved_state,
        Direction::East,
        false,
        true,
    ));
    assert!(world.set_block_entity(block_entity));
    let center = TEST_LOW_EXPLOSION_CENTER;
    let entity = item_entity(
        world,
        TEST_BLOCK_BOTTOM_CENTER + DVec3::X * NEAR_EXPOSURE_TARGET_DISTANCE,
    );
    let mut probe = ExplosionExposureProbe::new(world, &*entity, CLEAR_GRID_MIN, CLEAR_GRID_MAX);
    let live = probe.uncached(&*entity, center);
    assert!(live < 1.0, "the moving piston should occlude a sample");

    assert_eq!(probe.cached(&*entity, center).to_bits(), live.to_bits());
}

#[test]
fn exposure_clipping_uses_the_entity_collision_context() {
    let fixture = ready_world("explosion_entity_collision_context");
    let world = &fixture.world;
    assert!(world.set_block(
        TEST_WALL_POS,
        vanilla_blocks::POWDER_SNOW.default_state(),
        UpdateFlags::UPDATE_ALL,
    ));
    let entity = item_entity(
        world,
        TEST_BLOCK_BOTTOM_CENTER + DVec3::X * NEAR_EXPOSURE_TARGET_DISTANCE,
    );
    let center = TEST_LOW_EXPLOSION_CENTER;
    let mut shared_probe =
        ExplosionExposureProbe::new(world, &*entity, CLEAR_GRID_MIN, CLEAR_GRID_MAX);

    let walking = shared_probe.cached(&*entity, center);
    assert_eq!(walking.to_bits(), 1.0_f32.to_bits());

    // Powder snow only collides with entities that are not descending.
    entity.set_fall_distance(3.0);
    entity.set_shared_shift_key_down(true);
    assert!(exposure_is_descending(&*entity));
    let falling = shared_probe.cached(&*entity, center);
    assert_eq!(falling.to_bits(), 0.0_f32.to_bits());
    assert_eq!(
        falling.to_bits(),
        shared_probe.uncached(&*entity, center).to_bits()
    );
}

#[test]
fn trigger_explosion_flips_a_lever_without_breaking_blocks() {
    let fixture = ready_world("explosion_trigger_lever");
    let world = &fixture.world;
    let support = BlockPos::new(0, 63, 0);
    let lever_pos = BlockPos::new(0, 64, 0);
    let unpowered_lever = vanilla_blocks::LEVER
        .default_state()
        .set_value(&BlockStateProperties::ATTACH_FACE, AttachFace::Floor)
        .set_value(&BlockStateProperties::POWERED, false);
    assert!(world.set_block(
        support,
        vanilla_blocks::STONE.default_state(),
        UpdateFlags::UPDATE_ALL,
    ));
    assert!(world.set_block(lever_pos, unpowered_lever, UpdateFlags::UPDATE_ALL));

    world.explode(ExplosionOptions::new(
        TEST_BLOCK_CENTER,
        ENTITY_EFFECT_TEST_RADIUS,
        ExplosionInteraction::Trigger,
    ));

    let lever = world.get_block_state(lever_pos);
    assert_eq!(lever.get_block(), &vanilla_blocks::LEVER);
    assert!(lever.get_value(&BlockStateProperties::POWERED));
    assert_eq!(
        world.get_block_state(support).get_block(),
        &vanilla_blocks::STONE
    );
    let drops = world.get_entities_in_aabb_matching(
        &WorldAabb::new(-4.0, 60.0, -4.0, 5.0, 69.0, 5.0),
        |entity| entity.entity_type() == &vanilla_entities::ITEM,
    );
    assert!(drops.is_empty());
}

#[test]
fn trigger_explosion_extinguishes_lit_candles_and_candle_cakes() {
    let fixture = ready_world("explosion_trigger_candles");
    let world = &fixture.world;
    let candle_pos = BlockPos::new(0, 64, 0);
    let cake_pos = BlockPos::new(1, 64, 0);
    let lit = &BlockStateProperties::LIT;
    for pos in [candle_pos, cake_pos] {
        assert!(world.set_block(
            pos.below(),
            vanilla_blocks::STONE.default_state(),
            UpdateFlags::UPDATE_ALL,
        ));
    }
    assert!(world.set_block(
        candle_pos,
        vanilla_blocks::CANDLE.default_state().set_value(lit, true),
        UpdateFlags::UPDATE_ALL,
    ));
    assert!(
        world.set_block(
            cake_pos,
            vanilla_blocks::CANDLE_CAKE
                .default_state()
                .set_value(lit, true),
            UpdateFlags::UPDATE_ALL,
        )
    );

    world.explode(ExplosionOptions::new(
        TEST_BLOCK_CENTER,
        ENTITY_EFFECT_TEST_RADIUS,
        ExplosionInteraction::Trigger,
    ));

    let candle = world.get_block_state(candle_pos);
    assert_eq!(candle.get_block(), &vanilla_blocks::CANDLE);
    assert!(!candle.get_value(lit));
    let cake = world.get_block_state(cake_pos);
    assert_eq!(cake.get_block(), &vanilla_blocks::CANDLE_CAKE);
    assert!(!cake.get_value(lit));
}
