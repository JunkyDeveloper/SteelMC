//! Loot save tests that need vanilla barrels and chests.

use std::slice;
use std::sync::Arc;
use std::task::Poll;

use tokio::runtime::Builder;
use tokio::task::JoinSet;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{
    data_components::vanilla_components::SeededContainerLoot, item_stack::ItemStack,
    vanilla_blocks, vanilla_items,
};
use steel_utils::{BlockPos, ChunkPos, types::UpdateFlags};

use steel_core::bootstrap::init_globals;
use steel_core::inventory::container::Container as _;
use steel_core::loot::{OperationError, vanilla_loot_tables};
use steel_core::permission::PermissionSubjectIndex;
use steel_core::player::connection::NetworkConnection as _;
use steel_core::test_support::internals::{
    add_online_player, add_player, start_player_disconnect_saves,
};
use steel_core::test_support::server::{
    test_connection, test_player_with_connection, test_server, tick_server_jobs,
    world_contains_player,
};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};

#[test]
fn disconnect_saves_player_while_container_loot_is_pending() {
    init_globals();
    let fixture = fresh_test_world("loot_disconnect_snapshot");
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let world = &fixture.world;
        let server = test_server(Arc::clone(world), PermissionSubjectIndex::new())
            .await
            .expect("server");
        let player = test_player_with_connection(
            &server,
            Arc::clone(world),
            "LootPlayer",
            1,
            test_connection().connection,
        );
        assert!(add_online_player(&server, Arc::clone(&player)));
        assert!(add_player(world, Arc::clone(&player)));
        player
            .inventory
            .lock()
            .set_item(0, ItemStack::with_count(&vanilla_items::DIAMOND, 7));

        let pos = BlockPos::new(8, 64, 8);
        insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
        assert!(world.set_block(
            pos,
            vanilla_blocks::BARREL.default_state(),
            UpdateFlags::UPDATE_NONE,
        ));
        let owner = world.get_block_entity(pos).expect("barrel");
        let loot = owner.as_randomizable_container().expect("loot capability");
        let table = &vanilla_loot_tables::CHESTS_SPAWN_BONUS_CHEST;
        let reservation = world
            .request_loot_random(Some(table), 0)
            .await
            .expect("reserve loot stream");
        loot.set_loot_table(Some(SeededContainerLoot::new(table.key.clone(), 0)));
        let Err(OperationError::Pending(completion)) = loot.unpack_loot_table(Some(&player)) else {
            panic!("container loot should wait for the stream");
        };

        player.connection.close();
        let mut disconnect_tasks = JoinSet::new();
        start_player_disconnect_saves(&server, &mut disconnect_tasks);
        assert!(!world_contains_player(world, &player));
        while let Some(result) = disconnect_tasks.join_next().await {
            result.expect("player save");
        }
        let saved = server
            .player_data_storage
            .load_domain(world.domain(), player.gameprofile.id())
            .await
            .expect("load data")
            .expect("saved player");
        let item = saved
            .inventory
            .iter()
            .find(|slot| slot.slot == 0)
            .expect("saved inventory slot");
        assert!(item.item.is(&vanilla_items::DIAMOND));
        assert_eq!(item.item.count(), 7);
        assert!(completion.poll_result().is_pending());

        drop(reservation);
        tick_server_jobs(&server, 1);
        assert!(matches!(completion.poll_result(), Poll::Ready(Ok(()))));
        assert!(loot.loot_table().is_none());
    });
}

#[test]
fn pending_loot_menu_stays_closed_after_dimension_round_trip() {
    use glam::DVec3;

    use steel_protocol::packets::game::RelativeMovement;
    use steel_registry::vanilla_dimension_types;
    use steel_utils::{Identifier, types::Difficulty};

    use steel_core::{
        config::ResolvedDomainConfig,
        entity::Entity,
        portal::{TeleportPostTransition, TeleportTransition},
        test_support::internals::{change_world_within_domain, derived_game_time},
        test_support::server::{test_player_with_packets, test_server_with_worlds},
        test_support::{create_test_world_with_time_source, fresh_test_world_in_domain, use_block},
    };

    init_globals();
    let overworld_fixture = fresh_test_world_in_domain("loot_menu", "overworld");
    let overworld = &overworld_fixture.world;
    let nether_fixture = create_test_world_with_time_source(
        Identifier::new_static("loot_menu", "the_nether"),
        Difficulty::Normal,
        &vanilla_dimension_types::THE_NETHER,
        derived_game_time(overworld),
    );
    let nether = &nether_fixture.world;
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let domain = ResolvedDomainConfig {
            name: overworld.domain().to_owned(),
            default_world: overworld.key.clone(),
            worlds: vec![overworld.key.clone(), nether.key.clone()],
        };
        let server = test_server_with_worlds(
            domain.name.clone(),
            slice::from_ref(&domain),
            &[Arc::clone(overworld), Arc::clone(nether)],
            PermissionSubjectIndex::new(),
        )
        .await
        .expect("server");
        let pos = BlockPos::new(8, 64, 8);
        let position = pos.above().get_bottom_center();
        let player = test_player_with_packets(&server, Arc::clone(overworld), "TestPlayer", 1).0;
        player.base().set_position_local(position);
        insert_ready_full_chunk(overworld, ChunkPos::from_block_pos(pos));
        assert!(add_online_player(&server, Arc::clone(&player)));
        assert!(add_player(overworld, Arc::clone(&player)));
        player.set_client_loaded(true);
        assert!(overworld.set_block(
            pos,
            vanilla_blocks::CHEST.default_state(),
            UpdateFlags::UPDATE_NONE,
        ));
        let owner = overworld.get_block_entity(pos).expect("chest");
        let loot = owner.as_randomizable_container().expect("loot capability");
        let table = &vanilla_loot_tables::CHESTS_SPAWN_BONUS_CHEST;
        let reservation = overworld
            .request_loot_random(Some(table), 0)
            .await
            .expect("reserve loot stream");
        loot.set_loot_table(Some(SeededContainerLoot::new(table.key.clone(), 0)));
        use_block(overworld, pos, &player);
        let Err(OperationError::Pending(completion)) = loot.unpack_loot_table(Some(&player)) else {
            panic!("chest loot should wait for the stream");
        };
        assert!(!player.has_container_open());

        for target in [nether, overworld] {
            assert!(change_world_within_domain(
                &player,
                &TeleportTransition {
                    target_world: Arc::clone(target),
                    position,
                    rotation: (0.0, 0.0),
                    velocity: DVec3::ZERO,
                    relatives: RelativeMovement::NONE,
                    portal_cooldown: 0,
                    as_passenger: false,
                    post_transition: TeleportPostTransition::do_nothing(),
                }
            ));
        }
        player.set_client_loaded(true);
        drop(reservation);
        tick_server_jobs(&server, 1);

        assert!(matches!(completion.poll_result(), Poll::Ready(Ok(()))));
        assert!(
            !player.has_container_open(),
            "the old chest request reopened"
        );
        use_block(overworld, pos, &player);
        assert!(player.has_container_open());
    });
}
