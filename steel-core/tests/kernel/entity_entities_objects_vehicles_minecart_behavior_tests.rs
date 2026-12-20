//! Old minecart rail tests that need vanilla rail behaviors.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{
    BlockStateProperties, BoolProperty, EnumProperty, RailShape,
};
use steel_registry::{vanilla_blocks, vanilla_entities};
use steel_utils::{BlockPos, ChunkPos, Direction, types::UpdateFlags};

use steel_core::bootstrap::init_globals;
use steel_core::entity::SharedEntity;
use steel_core::entity::entities::objects::vehicles::MinecartEntity;
use steel_core::entity::entities::objects::vehicles::abstract_minecart::Parts as _;
use steel_core::entity::prelude::*;
use steel_core::test_support::internals::{minecart_move_along_track, minecart_rail_pos};
use steel_core::test_support::{TestWorld, fresh_test_world, insert_ready_full_chunk};

const RAIL_SHAPE: &EnumProperty<RailShape> = &BlockStateProperties::RAIL_SHAPE;
const POWERED: &BoolProperty = &BlockStateProperties::POWERED;
/// Largest rounding error allowed between vanilla and Steel minecart math.
const POSITION_EPSILON: f64 = 1.0e-12;

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= POSITION_EPSILON,
        "expected {expected}, got {actual}",
    );
}

fn assert_vec_close(actual: DVec3, expected: DVec3) {
    assert_close(actual.x, expected.x);
    assert_close(actual.y, expected.y);
    assert_close(actual.z, expected.z);
}

/// A fresh test world with `chunk` loaded.
fn test_world(key: &'static str, chunk: ChunkPos) -> TestWorld {
    init_globals();

    let fixture = fresh_test_world(key);
    insert_ready_full_chunk(&fixture.world, chunk);
    fixture
}

fn run_flat_track_case(
    key: &'static str,
    powered: bool,
    initial_vx: f64,
    conductors: &[Direction],
) -> (DVec3, DVec3) {
    let fixture = test_world(key, ChunkPos::new(0, 0));
    let world = &fixture.world;
    let pos = BlockPos::new(8, 64, 8);
    let flags = UpdateFlags::UPDATE_NONE | UpdateFlags::UPDATE_SKIP_ON_PLACE;

    assert!(world.set_block(pos.below(), vanilla_blocks::STONE.default_state(), flags,));

    let state = vanilla_blocks::POWERED_RAIL
        .default_state()
        .set_value(RAIL_SHAPE, RailShape::EastWest)
        .set_value(POWERED, powered);
    assert!(world.set_block(pos, state, flags));

    for &direction in conductors {
        assert!(world.set_block(
            pos.relative(direction),
            vanilla_blocks::STONE.default_state(),
            flags,
        ));
    }
    assert_eq!(world.get_block_state(pos), state);

    let start = DVec3::new(8.5, 64.0625, 8.5);
    let cart = MinecartEntity::new(
        &vanilla_entities::MINECART,
        8_001,
        start,
        Arc::downgrade(world),
    );
    let entity: SharedEntity = Arc::<MinecartEntity>::clone(&cart);

    world
        .try_add_entity(Arc::clone(&entity))
        .expect("minecart should enter the loaded chunk");

    cart.set_old_position_to_current();
    cart.set_velocity(DVec3::new(initial_vx, 0.0, 0.0));

    minecart_move_along_track(&cart.abstract_minecart(), world);

    (cart.position() - start, cart.velocity())
}

#[test]
fn unpowered_rail_braking_preserves_the_stop_threshold() {
    for sign in [-1.0, 1.0] {
        for (speed, expected_distance, expected_speed) in [(0.029, 0.0, 0.0), (0.03, 0.015, 0.0144)]
        {
            let (displacement, velocity) =
                run_flat_track_case("old_minecart_braking", false, sign * speed, &[]);

            assert_vec_close(displacement, DVec3::new(sign * expected_distance, 0.0, 0.0));
            assert_vec_close(velocity, DVec3::new(sign * expected_speed, 0.0, 0.0));
        }
    }
}

#[test]
fn powered_rail_accelerates_after_slowdown_and_caps_only_displacement() {
    for (initial_speed, expected_distance, expected_speed) in [
        (0.0104, 0.0104, 0.009_984),
        (0.0105, 0.0105, 0.070_08),
        (0.8, 0.4, 0.828),
    ] {
        let (displacement, velocity) = run_flat_track_case(
            "old_minecart_powered_acceleration",
            true,
            initial_speed,
            &[],
        );

        assert_vec_close(displacement, DVec3::new(expected_distance, 0.0, 0.0));
        assert_vec_close(velocity, DVec3::new(expected_speed, 0.0, 0.0));
    }
}

#[test]
fn rail_projection_handles_all_slopes_at_negative_coordinates() {
    let fixture = test_world("old_minecart_slope_projection", ChunkPos::new(-1, 0));
    let world = &fixture.world;
    let pos = BlockPos::new(-1, 64, 0);
    let flags = UpdateFlags::UPDATE_NONE | UpdateFlags::UPDATE_SKIP_ON_PLACE;

    assert!(world.set_block(pos.below(), vanilla_blocks::STONE.default_state(), flags,));

    for (shape, expected) in [
        (RailShape::AscendingEast, DVec3::new(-0.75, 64.3125, 0.5)),
        (RailShape::AscendingWest, DVec3::new(-0.75, 64.8125, 0.5)),
        (RailShape::AscendingNorth, DVec3::new(-0.5, 64.8125, 0.25)),
        (RailShape::AscendingSouth, DVec3::new(-0.5, 64.3125, 0.25)),
    ] {
        let state = vanilla_blocks::RAIL
            .default_state()
            .set_value(RAIL_SHAPE, shape);
        assert!(world.set_block(pos, state, flags));

        for input_y in [64.0, 65.0] {
            let projected = minecart_rail_pos(world, -0.75, input_y, 0.25)
                .expect("the position should project onto the rail");

            assert_vec_close(projected, expected);
        }
    }
}
