//! Container loot job tests that need the vanilla barrel.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};
use std::task::Poll;

use tokio::runtime::Builder;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{
    RegistryExt, data_components::vanilla_components::SeededContainerLoot, vanilla_blocks,
};
use steel_utils::{BlockPos, ChunkPos, Identifier, types::UpdateFlags};

use steel_core::bootstrap::init_globals;
use steel_core::entity::EntityMethods as _;
use steel_core::inventory::lock::ContainerLockGuard;
use steel_core::loot::{LOOT_TABLES, OperationError};
use steel_core::permission::PermissionSubjectIndex;
use steel_core::test_support::internals::{add_player, hold_loot_save_barrier, replace_loot_jobs};
use steel_core::test_support::server::{
    test_connection, test_player_with_connection, test_server, tick_server_jobs,
};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk, use_block};

const POS: BlockPos = BlockPos::new(8, 64, 8);

#[test]
fn concurrent_container_access_joins_one_generation_and_waits_without_inventory_locks() {
    init_globals();
    let fixture = fresh_test_world("loot_container_join");
    Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let world = &fixture.world;
            let server = test_server(Arc::clone(world), PermissionSubjectIndex::new())
                .await
                .expect("server");
            insert_ready_full_chunk(world, ChunkPos::from_block_pos(POS));
            assert!(world.set_block(
                POS,
                vanilla_blocks::BARREL.default_state(),
                UpdateFlags::UPDATE_NONE
            ));
            let owner = world.get_block_entity(POS).expect("barrel");
            let loot = owner.as_randomizable_container().expect("loot capability");
            loot.set_loot_table(Some(SeededContainerLoot::new(
                Identifier::vanilla_static("chests/spawn_bonus_chest"),
                12345,
            )));
            let saving = hold_loot_save_barrier(world).await;
            let Err(OperationError::Pending(first)) = loot.unpack_loot_table(None) else {
                panic!("access must wait for save")
            };
            let Err(OperationError::Pending(second)) = loot.unpack_loot_table(None) else {
                panic!("second access must join")
            };
            assert_eq!(server.jobs.len(), 1);
            let container = owner.container_ref().expect("inventory");
            assert!(matches!(
                ContainerLockGuard::lock_all(&[&container]),
                Err(OperationError::Pending(_))
            ));
            let deliveries = Arc::new(AtomicUsize::new(0));
            for completion in [&first, &second] {
                let deliveries = Arc::clone(&deliveries);
                completion.on_complete(move |result| {
                    result.expect("generation");
                    deliveries.fetch_add(1, Ordering::Relaxed);
                });
            }
            drop(saving);
            tick_server_jobs(&server, 1);
            assert!(matches!(first.poll_result(), Poll::Ready(Ok(()))));
            assert_eq!(deliveries.load(Ordering::Relaxed), 2);
            assert!(loot.loot_table().is_none());
            let guard = ContainerLockGuard::lock_all(&[&container]).expect("ready inventory");
            assert!(
                !guard
                    .get(container.container_id())
                    .expect("container")
                    .is_empty()
            );
        });
}

#[test]
fn container_loot_retries_when_scheduling_fails_or_the_job_is_cancelled() {
    init_globals();
    let fixture = fresh_test_world("loot_container_retry");
    Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let world = &fixture.world;
            let server = test_server(Arc::clone(world), PermissionSubjectIndex::new())
                .await
                .expect("server");
            insert_ready_full_chunk(world, ChunkPos::from_block_pos(POS));
            assert!(world.set_block(
                POS,
                vanilla_blocks::BARREL.default_state(),
                UpdateFlags::UPDATE_NONE,
            ));
            let owner = world.get_block_entity(POS).expect("barrel");
            let loot = owner.as_randomizable_container().expect("loot capability");
            let key = Identifier::vanilla_static("chests/spawn_bonus_chest");
            let reservation = world
                .request_loot_random(LOOT_TABLES.by_key(&key), 0)
                .await
                .expect("reserve stream");
            let table = SeededContainerLoot::new(key, 0);
            loot.set_loot_table(Some(table.clone()));

            let jobs = replace_loot_jobs(world, Weak::new());
            assert!(matches!(
                loot.unpack_loot_table(None),
                Err(OperationError::SchedulerUnavailable)
            ));
            replace_loot_jobs(world, jobs);
            let Err(OperationError::Pending(completion)) = loot.unpack_loot_table(None) else {
                panic!("access after scheduler recovery should start a new job");
            };

            server.jobs.cancel_all();
            assert!(matches!(
                completion.poll_result(),
                Poll::Ready(Err(OperationError::Cancelled))
            ));
            assert_eq!(loot.loot_table(), Some(table));
            drop(reservation);

            loot.unpack_loot_table(None).expect("retry cancelled loot");
            assert!(loot.loot_table().is_none());
            let container = owner.container_ref().expect("inventory");
            let guard = ContainerLockGuard::lock_all(&[&container]).expect("ready inventory");
            assert!(
                !guard
                    .get(container.container_id())
                    .expect("barrel container")
                    .is_empty()
            );
        });
}

#[test]
fn pending_barrel_open_resumes_once_and_close_supersedes_it() {
    for cancel in [false, true] {
        init_globals();
        let fixture = fresh_test_world("loot_container_open");
        Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(async {
                let world = &fixture.world;
                let server = test_server(Arc::clone(world), PermissionSubjectIndex::new())
                    .await
                    .expect("server");
                insert_ready_full_chunk(world, ChunkPos::from_block_pos(POS));
                assert!(world.set_block(
                    POS,
                    vanilla_blocks::BARREL.default_state(),
                    UpdateFlags::UPDATE_NONE
                ));
                let player = test_player_with_connection(
                    &server,
                    Arc::clone(world),
                    "LootOpener",
                    1,
                    test_connection().connection,
                );
                player.set_client_loaded(true);
                player
                    .try_set_position(POS.get_center())
                    .expect("player position");
                assert!(add_player(world, Arc::clone(&player)));
                let owner = world.get_block_entity(POS).expect("barrel");
                let loot = owner.as_randomizable_container().expect("loot");
                let key = Identifier::vanilla_static("chests/spawn_bonus_chest");
                let reservation = world
                    .request_loot_random(LOOT_TABLES.by_key(&key), 0)
                    .await
                    .expect("reserve");
                loot.set_loot_table(Some(SeededContainerLoot::new(key, 0)));
                use_block(world, POS, &player);
                assert!(!player.has_container_open());
                if cancel {
                    player.close_container();
                }
                drop(reservation);
                tick_server_jobs(&server, 1);
                assert_eq!(player.has_container_open(), !cancel);
                assert!(loot.loot_table().is_none());
            });
    }
}
