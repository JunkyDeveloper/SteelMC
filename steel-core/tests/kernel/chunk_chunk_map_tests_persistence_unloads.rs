//! Chunk unload tests that need vanilla block entities and loot containers.

use std::sync::{Arc, Weak};
use std::task::Poll;

use tokio::runtime::Builder;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{init_vanilla_registry, vanilla_blocks};
use steel_utils::{BlockPos, BlockStateId, ChunkPos};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::SharedBlockEntity;
use steel_core::block_entity::entities::SignBlockEntity;
use steel_core::chunk::chunk_ticket_manager::ChunkTicketLevel;
use steel_core::chunk::full_chunk::FullChunkRef;

/// Places `state` at `pos` in `full` and registers `block_entity` there without block callbacks.
fn add_block_entity(
    full: FullChunkRef<'_>,
    pos: BlockPos,
    state: BlockStateId,
    block_entity: SharedBlockEntity,
) -> SharedBlockEntity {
    let Ok(relative_y) = usize::try_from(pos.y() - full.min_y()) else {
        panic!("test block entity position must be inside the chunk height");
    };
    full_chunk_common(&full).sections.set_relative_block(
        (pos.x() & 15) as usize,
        relative_y,
        (pos.z() & 15) as usize,
        state,
    );
    assert!(full.add_and_register_block_entity(Arc::clone(&block_entity)));
    block_entity
}

fn add_test_sign(full: FullChunkRef<'_>, pos: BlockPos) -> SharedBlockEntity {
    let state = vanilla_blocks::OAK_SIGN.default_state();
    let sign = Arc::new(SignBlockEntity::new(full.level_weak(), pos, state));
    add_block_entity(full, pos, state, sign)
}

use steel_registry::data_components::vanilla_components::SeededContainerLoot;
use steel_utils::types::UpdateFlags;

use steel_core::block_entity::BlockEntityLifecycleExt as _;
use steel_core::block_entity::entities::ComparatorBlockEntity;
use steel_core::bootstrap::init_globals;
use steel_core::chunk::status::ChunkStatus;
use steel_core::inventory::lock::ContainerLockGuard;
use steel_core::loot::{OperationError, vanilla_loot_tables};
use steel_core::server::jobs::ServerJobQueue;
use steel_core::test_support::internals::{
    clear_chunk_dirty, finish_block_entity_unloads, full_chunk_common,
    has_indexed_scheduled_tick_head, has_registered_full_chunk_ticks, insert_active_full_holder,
    is_chunk_unloading, load_saved_block_entity, process_unloads, rebuild_ticking_chunk_snapshot,
    reconcile_ticking_readiness, registered_block_entity_ticker_count, replace_loot_jobs,
    schedule_chunk_block_tick, set_simulation_level, update_chunk_level,
};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};

fn add_test_comparator(full: FullChunkRef<'_>, pos: BlockPos) -> SharedBlockEntity {
    let state = vanilla_blocks::COMPARATOR.default_state();
    let comparator = Arc::new(ComparatorBlockEntity::new(full.level_weak(), pos, state));
    add_block_entity(full, pos, state, comparator)
}

#[test]
fn unload_saves_loot_completed_after_the_chunk_leaves_the_active_map() {
    const BARREL_POS: BlockPos = BlockPos::new(8, 64, 8);
    init_globals();
    let fixture = fresh_test_world("loot_container_unload");
    Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(async {
            let world = &fixture.world;
            let jobs = Arc::new(ServerJobQueue::new());
            replace_loot_jobs(world, Arc::downgrade(&jobs));
            let map = &world.chunk_map;
            map.stop_generation_refill_loop();
            let pos = ChunkPos::from_block_pos(BARREL_POS);
            let holder = insert_ready_full_chunk(world, pos);
            assert!(world.set_block(
                BARREL_POS,
                vanilla_blocks::BARREL.default_state(),
                UpdateFlags::UPDATE_NONE,
            ));
            let owner = world.get_block_entity(BARREL_POS).expect("barrel");
            let loot = owner.as_randomizable_container().expect("loot capability");
            let table = &vanilla_loot_tables::CHESTS_SPAWN_BONUS_CHEST;
            loot.set_loot_table(Some(SeededContainerLoot::new(table.key.clone(), 0)));
            map.save_all_chunks().await.expect("save unopened barrel");
            assert!(
                !holder
                    .try_chunk(ChunkStatus::Full)
                    .expect("full chunk")
                    .is_dirty()
            );
            drop(holder);

            let random = world
                .request_loot_random(Some(table), 0)
                .await
                .expect("reserve stream");
            let Err(OperationError::Pending(completion)) = loot.unpack_loot_table(None) else {
                panic!("loot should wait for the stream");
            };
            update_chunk_level(world, pos, None);
            rebuild_ticking_chunk_snapshot(world);
            map.broadcast_changed_chunks();
            process_unloads(world);
            assert!(is_chunk_unloading(world, pos));
            assert!(world.get_block_entity(BARREL_POS).is_none());

            drop(random);
            jobs.tick(Weak::new(), 1, false);
            assert!(matches!(completion.poll_result(), Poll::Ready(Ok(()))));
            process_unloads(world);
            map.task_tracker.close();
            map.task_tracker.wait().await;
            process_unloads(world);
            assert!(!is_chunk_unloading(world, pos));

            let barrel = load_saved_block_entity(world, BARREL_POS)
                .await
                .expect("load chunk")
                .expect("saved barrel");
            assert!(
                barrel
                    .as_randomizable_container()
                    .expect("loot capability")
                    .loot_table()
                    .is_none(),
                "reloaded barrel still has its unopened loot table"
            );
            let container = barrel.container_ref().expect("inventory");
            let guard = ContainerLockGuard::lock_all(&[&container]).expect("saved inventory");
            assert!(
                !guard
                    .get(container.container_id())
                    .expect("barrel container")
                    .is_empty()
            );
        });
}

#[test]
fn final_full_chunk_unload_finalizes_chunk_owned_tick_queues() {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_test_world("chunk_owned_tick_unload");
    let world = &world_fixture.world;
    let chunk_pos = ChunkPos::new(0, 0);
    let holder = insert_ready_full_chunk(world, chunk_pos);
    let Some(chunk) = holder.try_full_chunk() else {
        panic!("inserted test chunk must remain Full");
    };
    let block_entity_pos = BlockPos::new(1, 64, 1);
    let block_entity = add_test_comparator(chunk, block_entity_pos);
    let sign_pos = BlockPos::new(2, 64, 1);
    let sign = add_test_sign(chunk, sign_pos);
    schedule_chunk_block_tick(chunk, BlockPos::new(3, 64, 1), &vanilla_blocks::STONE, 10);
    clear_chunk_dirty(chunk);
    assert!(has_registered_full_chunk_ticks(world, chunk_pos));
    assert!(has_indexed_scheduled_tick_head(world, chunk_pos));
    assert_eq!(registered_block_entity_ticker_count(world), 1);

    update_chunk_level(world, chunk_pos, None);
    rebuild_ticking_chunk_snapshot(world);
    drop(holder);
    let _runtime_guard = world.chunk_map.chunk_runtime.enter();
    process_unloads(world);

    assert!(!is_chunk_unloading(world, chunk_pos));
    assert!(!has_registered_full_chunk_ticks(world, chunk_pos));
    assert!(!has_indexed_scheduled_tick_head(world, chunk_pos));
    assert!(block_entity.is_removed());
    assert!(sign.is_removed());
    assert_eq!(registered_block_entity_ticker_count(world), 1);

    finish_block_entity_unloads(world);
    assert_eq!(registered_block_entity_ticker_count(world), 0);
}

#[test]
fn weak_revival_stays_dormant_until_the_same_holder_returns_to_full() {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_test_world("weak_full_chunk_revival");
    let world = &world_fixture.world;
    let chunk_pos = ChunkPos::new(0, 0);
    let sign_pos = BlockPos::new(1, 64, 1);
    let original = insert_ready_full_chunk(world, chunk_pos);

    update_chunk_level(world, chunk_pos, None);
    let Some(revived) = update_chunk_level(world, chunk_pos, Some(ChunkTicketLevel::MAX)) else {
        panic!("a weak load level should revive the unloading holder");
    };
    assert!(Arc::ptr_eq(&original, &revived));

    let Some(chunk) = revived.try_full_chunk() else {
        panic!("weak revival should preserve the serialized Full chunk");
    };
    let _sign = add_test_sign(chunk, sign_pos);
    assert_eq!(registered_block_entity_ticker_count(world), 0);

    insert_active_full_holder(
        world,
        ChunkPos::new(8, 8),
        ChunkTicketLevel::FULL_CHUNK,
        Vec::new(),
    );
    let snapshot_changed = reconcile_ticking_readiness(world)
        .expect("the unrelated Full publication should reconcile");
    assert!(
        !snapshot_changed,
        "a Full publication without a readiness transition must keep the snapshot"
    );
    assert_eq!(
        registered_block_entity_ticker_count(world),
        0,
        "another holder's publication must not activate a weakly loaded chunk"
    );

    update_chunk_level(
        world,
        chunk_pos,
        Some(ChunkTicketLevel::BLOCK_TICKING_CHUNK),
    );
    set_simulation_level(&revived, Some(ChunkTicketLevel::BLOCK_TICKING_CHUNK));
    reconcile_ticking_readiness(world)
        .expect("the promoted holder's Full publication should reconcile");
    assert_eq!(
        registered_block_entity_ticker_count(world),
        1,
        "promotion back to Full must activate the holder's staged ticker"
    );
}
