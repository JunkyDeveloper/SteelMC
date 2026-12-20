//! Container openers counter tests that need the vanilla chest.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{init_vanilla_registry, vanilla_attributes, vanilla_blocks};
use steel_utils::types::GameType;
use steel_utils::{BlockPos, ChunkPos, types::UpdateFlags};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::container_openers_counter::ContainerOpenersCounter;
use steel_core::block_entity::init_block_entities;
use steel_core::entity::prelude::*;
use steel_core::inventory::lock::ContainerRef;
use steel_core::test_support::internals::{
    add_player, openers_max_interaction_range, remove_player_for_world_change, restore_game_modes,
};
use steel_core::test_support::{
    TestPlayerBuilder, fresh_test_world, insert_ready_full_chunk, use_block,
};

#[test]
fn recheck_tracks_live_menus_ranges_and_spectators() {
    init_vanilla_registry();
    init_behaviors();
    init_block_entities();
    let fixture = fresh_test_world("chest_openers_recheck");
    let world = &fixture.world;
    let pos = BlockPos::new(5, 64, 5);
    insert_ready_full_chunk(world, ChunkPos::new(0, 0));
    assert!(world.set_block(
        pos,
        vanilla_blocks::CHEST.default_state(),
        UpdateFlags::UPDATE_NONE
    ));
    let player = TestPlayerBuilder::new(Arc::clone(world), "Viewer", 42).build();
    player.set_client_loaded(true);
    player.base().set_position_local(DVec3::new(5.5, 64.0, 5.5));
    assert!(add_player(world, Arc::clone(&player)));
    let container = ContainerRef::from_block_entity(world.get_block_entity(pos).expect("chest"))
        .expect("inventory");
    use_block(world, pos, &player);
    assert!(player.has_container_open());
    let counter = ContainerOpenersCounter::default();
    assert_eq!(counter.increment(player.as_ref()).current, 1);
    assert_eq!(counter.increment(player.as_ref()).current, 2);
    assert_eq!(
        counter
            .recheck(world, pos, container.container_id())
            .current,
        1,
        "one live menu corrects stale increments"
    );
    player
        .living()
        .attributes()
        .lock()
        .set_base_value(vanilla_attributes::BLOCK_INTERACTION_RANGE, 2.0);
    counter.recheck(world, pos, container.container_id());
    assert_eq!(openers_max_interaction_range(&counter), 2.0);
    restore_game_modes(&player, GameType::Spectator, None);
    assert_eq!(
        counter
            .recheck(world, pos, container.container_id())
            .current,
        0
    );
    assert_eq!(openers_max_interaction_range(&counter), 0.0);
    restore_game_modes(&player, GameType::Survival, None);
    assert_eq!(
        counter
            .recheck(world, pos, container.container_id())
            .current,
        1
    );
    player.do_close_container();
    assert_eq!(
        counter
            .recheck(world, pos, container.container_id())
            .current,
        0
    );
    remove_player_for_world_change(world, &player);
}
