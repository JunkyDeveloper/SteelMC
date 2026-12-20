//! Block event queue tests that need the vanilla end gateway.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{init_vanilla_registry, vanilla_blocks};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, ChunkPos, Downcast as _};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::entities::EndGatewayBlockEntity;
use steel_core::chunk::chunk_ticket_manager::ChunkTicketLevel;
use steel_core::test_support::internals::{
    pending_block_event_count, run_block_events, set_simulation_level,
};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};

#[test]
fn server_queue_defers_then_dispatches_the_current_block_event() {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_test_world("server_block_event_queue");
    let world = &world_fixture.world;
    let pos = BlockPos::new(1, 64, 1);
    let holder = insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    assert!(world.set_block(
        pos,
        vanilla_blocks::END_GATEWAY.default_state(),
        UpdateFlags::UPDATE_NONE,
    ));
    let gateway = world
        .get_block_entity(pos)
        .expect("placing an end gateway should create its block entity");
    assert!(
        !gateway
            .downcast_ref::<EndGatewayBlockEntity>()
            .expect("the gateway should have its concrete block entity")
            .is_cooling_down()
    );

    world.block_event(pos, &vanilla_blocks::STONE, 1, 0);
    run_block_events(world);
    assert_eq!(pending_block_event_count(world), 0);
    assert!(
        !gateway
            .downcast_ref::<EndGatewayBlockEntity>()
            .expect("the gateway should remain concrete")
            .is_cooling_down()
    );

    world.block_event(pos, &vanilla_blocks::END_GATEWAY, 2, 0);
    run_block_events(world);
    assert_eq!(pending_block_event_count(world), 0);
    assert!(
        !gateway
            .downcast_ref::<EndGatewayBlockEntity>()
            .expect("the gateway should remain concrete")
            .is_cooling_down()
    );

    set_simulation_level(&holder, None);
    world.block_event(pos, &vanilla_blocks::END_GATEWAY, 1, 0);
    world.block_event(pos, &vanilla_blocks::END_GATEWAY, 1, 0);
    assert_eq!(pending_block_event_count(world), 1);
    run_block_events(world);
    assert_eq!(pending_block_event_count(world), 1);
    assert!(
        !gateway
            .downcast_ref::<EndGatewayBlockEntity>()
            .expect("the gateway should remain concrete")
            .is_cooling_down()
    );

    set_simulation_level(&holder, Some(ChunkTicketLevel::BLOCK_TICKING_CHUNK));
    run_block_events(world);

    assert_eq!(pending_block_event_count(world), 0);
    assert!(
        gateway
            .downcast_ref::<EndGatewayBlockEntity>()
            .expect("the gateway should remain concrete")
            .is_cooling_down()
    );
}
