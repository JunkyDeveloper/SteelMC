//! Server-level tests that run vanilla built-in commands, so they need the content crates
//! the facade links.

use std::env::consts::OS;
use std::future::Future;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use glam::DVec3;
use tokio::{
    fs,
    runtime::Builder,
    time::{sleep, timeout},
};
use uuid::Uuid;

use steel_core::behavior::init_behaviors;
use steel_core::bootstrap::init_globals;
use steel_core::chunk::chunk_map::ChunkMapGameTickTimings;
use steel_core::command::execution::{CommandResultCallback, ExecutionCommandSource as _};
use steel_core::entity::SharedEntity;
use steel_core::entity::entities::ItemEntity;
use steel_core::entity::prelude::*;
use steel_core::inventory::lock::ContainerLockGuard;
use steel_core::loot::{LOOT_TABLES, OperationError};
use steel_core::permission::PermissionSubjectIndex;
use steel_core::player::Player;
use steel_core::portal::WorldEntry;
use steel_core::test_support::server::*;
use steel_core::test_support::{
    fresh_loaded_test_world, fresh_test_world, insert_ready_full_chunk,
};
use steel_core::world::WorldGameTickTimings;
use steel_registry::packets::play::{
    C_CLEAR_TITLES, C_SET_ACTION_BAR_TEXT, C_SET_SUBTITLE_TEXT, C_SET_TITLE_TEXT,
    C_SET_TITLES_ANIMATION,
};
use steel_registry::{
    RegistryExt, blocks::block_state_ext::BlockStateExt,
    data_components::vanilla_components::SeededContainerLoot, vanilla_blocks, vanilla_items,
};
use steel_utils::locks::SyncMutex;
use steel_utils::text::DisplayResolutor;
use steel_utils::{BlockPos, ChunkPos, Downcast as _, Identifier, WorldAabb, types::UpdateFlags};

const POS: BlockPos = BlockPos::new(8, 64, 8);

#[test]
fn domain_command_accepts_its_forms_and_keeps_the_players_own_rotation() {
    TwoDomains::run("rot_spawn", async |domains| {
        let player = domains.join_source(91);
        player.set_rotation((77.0, 12.0));
        let source = domains.operator_source(&player);
        let server = &domains.server;

        // The forms `/domain` accepts: a world alone, with a location, with a location and a
        // rotation, or with only a rotation.
        let world_key = &domains.target.key;
        let accepted = |command: &str| command_parses(server, &source, command);
        for command in [
            format!("domain {world_key}"),
            format!("domain {world_key} 1 2 3"),
            format!("domain {world_key} 1 2 3 45 10"),
            format!("domain {world_key} 45 10"),
        ] {
            assert!(accepted(&command), "{command} should be accepted");
        }
        for command in [
            format!("domain {world_key} 1 2 3 4"),
            format!("domain {world_key} abc"),
        ] {
            assert!(!accepted(&command), "{command} should be rejected");
        }

        // `rotated` changes the source's rotation but not the player's, as for `/tp`.
        run_command(
            server,
            source,
            &format!("execute rotated 0 0 run domain {world_key} 10 70 10"),
        );
        domains.run_domain_switches().await;

        assert!(world_contains_player(domains.target, &player));
        assert_eq!(player.position(), DVec3::new(10.5, 70.0, 10.5));
        assert_eq!(player.rotation(), (77.0, 12.0));
    });
}

#[test]
fn domain_and_teleport_check_the_location_and_rotation_like_vanilla() {
    TwoDomains::run("huge_rot", async |domains| {
        let player = domains.join_source(92);
        player.set_rotation((77.0, 12.0));
        let server = &domains.server;
        // A source captures the player's rotation, so each command gets a fresh one.
        let source = || domains.operator_source(&player);

        // The yaw parses as a double too large for `f32`, so it becomes infinite. Vanilla discards
        // a rotation component that is not finite and keeps the entity's own.
        let huge = format!("1{}", "0".repeat(45));
        run_command(server, source(), &format!("tp @s 0 70 0 {huge} 30"));
        assert_eq!(player.rotation(), (77.0, 30.0));
        run_command(server, source(), &format!("tp @s 0 70 0 ~{huge} ~"));
        assert_eq!(player.rotation(), (77.0, 30.0));

        let world_key = &domains.target.key;
        // Outside the spawnable bounds `/domain` fails like `/teleport` and queues nothing.
        run_command(
            server,
            source(),
            &format!("domain {world_key} 30000000 70 0"),
        );
        assert!(!domains.has_pending_domain_switches());

        for (command, expected) in [
            (format!("domain {world_key} 1 70 1 {huge} 30"), (77.0, 30.0)),
            (format!("domain {world_key} {huge} 30"), (77.0, 30.0)),
            (format!("domain {world_key} 1 70 1 370 30"), (10.0, 30.0)),
        ] {
            run_command(server, source(), &command);
            let Some(entry) = domains.take_pending_entry(&player) else {
                panic!("{command} should queue a domain switch");
            };
            let rotation = match entry {
                WorldEntry::Exact(spawn) => spawn.rotation,
                WorldEntry::Rotation(rotation) => rotation,
                WorldEntry::Usual => panic!("{command} should not queue the usual entry"),
            };
            assert_eq!(rotation, expected, "{command}");
        }
    });
}

#[test]
fn damage_command_records_by_entity_as_the_responsible_player() {
    let world_fixture = fresh_test_world("damage-command-attribution");
    let world = &world_fixture.world;
    let runtime = Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        panic!("test runtime should initialize");
    };
    runtime.block_on(async {
        let server = test_server(Arc::clone(world), PermissionSubjectIndex::new()).await;
        let Ok(server) = server else {
            panic!("test server should initialize");
        };

        let target_uuid = Uuid::from_u128(1);
        let attacker_uuid = Uuid::from_u128(2);
        let (target, _) =
            test_player_with_uuid_and_packets(&server, Arc::clone(world), target_uuid, "Victim", 1);
        let (attacker, _) = test_player_with_uuid_and_packets(
            &server,
            Arc::clone(world),
            attacker_uuid,
            "Attacker",
            101,
        );

        join_test_player(&server, world, &target);
        join_test_player(&server, world, &attacker);

        let source = console_source(&server);
        run_command(
            &server,
            source,
            "damage Victim 1 minecraft:player_attack by Attacker",
        );

        assert_eq!(
            target.living().last_hurt_by_player_uuid(),
            Some(attacker_uuid),
            "the `by` entity must be recorded as the player responsible for damage"
        );

        drop((target, attacker));
        drop(server);
    });
}

#[test]
fn title_command_delivers_vanilla_packets_to_recorded_connections() {
    let world_fixture = fresh_test_world("title-command");
    let world = &world_fixture.world;
    let runtime = Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        panic!("test runtime should initialize");
    };

    runtime.block_on(async {
        let server = test_server(Arc::clone(world), PermissionSubjectIndex::new()).await;
        let Ok(server) = server else {
            panic!("test server should initialize");
        };

        let (alice, alice_packets) =
            test_player_with_packets(&server, Arc::clone(world), "Alice", 1);
        let (bob, bob_packets) = test_player_with_packets(&server, Arc::clone(world), "Bob", 2);
        join_test_player(&server, world, &alice);
        join_test_player(&server, world, &bob);

        let execute = |command: &str, source_entity: Option<SharedEntity>| -> (bool, i32) {
            let result = Arc::new(SyncMutex::new(None));
            let result_for_callback = Arc::clone(&result);
            let callback = CommandResultCallback::new(move |success, value| {
                *result_for_callback.lock() = Some((success, value));
            });
            let mut source = console_source(&server);
            if let Some(source_entity) = source_entity {
                source = source.with_entity(source_entity);
            }
            run_command(&server, source.with_callback(callback), command);

            let Some(result) = *result.lock() else {
                panic!("title command should report a result");
            };
            result
        };

        assert_eq!(
            execute(
                "title @a title {text:\"Hello \",extra:[{selector:\"@s\"}]}",
                Some(Arc::<Player>::clone(&alice)),
            ),
            (true, 2)
        );
        let mut titles = packet_payloads(&alice_packets, C_SET_TITLE_TEXT)
            .into_iter()
            .chain(packet_payloads(&bob_packets, C_SET_TITLE_TEXT))
            .map(|payload| decode_text_component(&payload).to_plain(&DisplayResolutor))
            .collect::<Vec<_>>();
        titles.sort_unstable();
        assert_eq!(titles, ["Hello Alice", "Hello Alice"]);

        assert_eq!(
            execute("title Alice subtitle {text:\"Sub\"}", None),
            (true, 1)
        );
        let subtitle = packet_payloads(&alice_packets, C_SET_SUBTITLE_TEXT);
        assert_eq!(subtitle.len(), 1);
        assert_eq!(
            decode_text_component(&subtitle[0]).to_plain(&DisplayResolutor),
            "Sub"
        );

        assert_eq!(
            execute("title Bob actionbar {text:\"Bar\"}", None),
            (true, 1)
        );
        let actionbar = packet_payloads(&bob_packets, C_SET_ACTION_BAR_TEXT);
        assert_eq!(actionbar.len(), 1);
        assert_eq!(
            decode_text_component(&actionbar[0]).to_plain(&DisplayResolutor),
            "Bar"
        );

        assert_eq!(execute("title @a times 1.5s 2t 3t", None), (true, 2));
        let expected_times = [0, 0, 0, 30, 0, 0, 0, 2, 0, 0, 0, 3];
        let alice_times = packet_payloads(&alice_packets, C_SET_TITLES_ANIMATION);
        let bob_times = packet_payloads(&bob_packets, C_SET_TITLES_ANIMATION);
        assert_eq!(alice_times, [expected_times]);
        assert_eq!(bob_times, [expected_times]);

        assert_eq!(execute("title Alice clear", None), (true, 1));
        assert_eq!(packet_payloads(&alice_packets, C_CLEAR_TITLES), [vec![0]]);
        assert_eq!(execute("title Bob reset", None), (true, 1));
        assert_eq!(packet_payloads(&bob_packets, C_CLEAR_TITLES), [vec![1]]);

        drop((alice, bob, server));
    });
}

#[test]
fn setblock_command_places_blocks_and_keep_mode_skips_occupied_positions() {
    use steel_registry::blocks::block_state_ext::BlockStateExt as _;
    use steel_registry::init_vanilla_registry;

    use steel_core::block_entity::init_block_entities;

    init_vanilla_registry();
    init_behaviors();
    init_block_entities();
    let world_fixture = fresh_loaded_test_world("setblock-command");
    let world = &world_fixture.world;
    let runtime = Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        panic!("test runtime should initialize");
    };
    runtime.block_on(async {
        let server = test_server(Arc::clone(world), PermissionSubjectIndex::new()).await;
        let Ok(server) = server else {
            panic!("test server should initialize");
        };

        let run = |command: &str| {
            let source = console_source(&server);
            run_command(&server, source, command);
        };

        let pos = BlockPos::new(8, 64, 8);
        run("setblock 8 64 8 minecraft:stone");
        assert_eq!(
            world.get_block_state(pos).get_block(),
            &vanilla_blocks::STONE,
            "setblock must place the requested block"
        );

        run("setblock 8 64 8 minecraft:dirt keep");
        assert_eq!(
            world.get_block_state(pos).get_block(),
            &vanilla_blocks::STONE,
            "keep mode must not replace an occupied position"
        );

        drop(server);
    });
}

#[test]
fn setblock_destroy_delivers_pending_contents_before_a_save_can_snapshot_entities() {
    init_globals();
    let fixture = fresh_test_world("loot_container_removal");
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
            let loot = owner.as_randomizable_container().expect("loot");
            let key = Identifier::vanilla_static("chests/spawn_bonus_chest");
            let reservation = world
                .request_loot_random(LOOT_TABLES.by_key(&key), 0)
                .await
                .expect("reserve stream");
            loot.set_loot_table(Some(SeededContainerLoot::new(key, 0)));
            assert!(matches!(
                loot.unpack_loot_table(None),
                Err(OperationError::Pending(_))
            ));
            let source = console_source(&server);
            run_command(&server, source, "setblock 8 64 8 minecraft:stone destroy");
            assert_eq!(
                world.get_block_state(POS).get_block(),
                &vanilla_blocks::STONE
            );
            assert!(world.get_block_entity(POS).is_none());

            let bounds = WorldAabb::new(0.0, 60.0, 0.0, 16.0, 70.0, 16.0);
            let has_contents_drops = || {
                !world
                    .get_entities_in_aabb_matching(&bounds, |entity| {
                        entity
                            .downcast_ref::<ItemEntity>()
                            .is_some_and(|item| !item.item().is(&vanilla_items::BARREL))
                    })
                    .is_empty()
            };
            assert!(!has_contents_drops());
            let mut save = pin!(loot_save_barrier(world));
            let mut task = Context::from_waker(Waker::noop());
            assert!(save.as_mut().poll(&mut task).is_pending());
            drop(reservation);
            tick_server_jobs(&server, 1);
            let Poll::Ready(()) = save.as_mut().poll(&mut task) else {
                panic!("loot must finish")
            };
            assert!(has_contents_drops());
            let container = owner.container_ref().expect("inventory");
            let guard = ContainerLockGuard::lock_all(&[&container]).expect("ready");
            assert!(
                guard
                    .get(container.container_id())
                    .expect("container")
                    .is_empty()
            );
        });
}

#[test]
fn perf_start_stop_writes_a_json_report() {
    let world_fixture = fresh_test_world("perf-command");
    let world = &world_fixture.world;
    let runtime = Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        panic!("test runtime should initialize");
    };

    runtime.block_on(async {
        let server = test_server(Arc::clone(world), PermissionSubjectIndex::new()).await;
        let Ok(server) = server else {
            panic!("test server should initialize");
        };

        let results_dir = test_storage_root("perf-report");
        set_perf_results_dir(&server, results_dir.clone());

        let source = console_source(&server);
        run_command(&server, source.clone(), "perf start");

        let key = world.key.clone();
        let timings = WorldGameTickTimings {
            elapsed: Duration::from_millis(42),
            chunk_map: ChunkMapGameTickTimings::default(),
            entity_tick: Duration::from_millis(3),
        };
        assert!(!record_perf_tick(
            &server,
            Duration::from_millis(42),
            &key,
            timings
        ));

        run_command(&server, source, "perf stop");

        let report = wait_for_report(&results_dir).await;
        assert_eq!(report["tick_count"], 1);
        assert_eq!(report["system"]["operating_system"], OS);
        assert_eq!(
            report["server"]["view_distance"],
            server.config.view_distance
        );
        let world_key = world.key.to_string();
        let sample = &report["samples"][0];
        assert!(
            sample["tick_ms"]
                .as_f64()
                .is_some_and(|value| (value - 42.0).abs() < f64::EPSILON)
        );
        let world_sample = &sample["worlds"][world_key.as_str()];
        assert!(
            world_sample["tick_ms"]
                .as_f64()
                .is_some_and(|value| (value - 42.0).abs() < f64::EPSILON)
        );
        assert!(
            world_sample["entity_tick_ms"]
                .as_f64()
                .is_some_and(|value| (value - 3.0).abs() < f64::EPSILON)
        );
        assert!(world_sample["chunk_map"]["tick_chunks"].is_number());
        assert!(world_sample["counts"]["tickable_chunks"].is_number());
        assert!(world_sample["counts"]["readiness_lookup_evictions"].is_number());
        let world_report = &report["worlds"][world_key.as_str()];
        assert!(world_report["difficulty"].is_string());
        // Captured from the loaded level data, not left at the empty default.
        assert!(world_report["gamerules"]["random_tick_speed"].is_number());

        fs::remove_dir_all(results_dir)
            .await
            .expect("test report directory should be removable");
    });
}

/// Polls `directory` until the spawned report task writes a complete JSON document.
async fn wait_for_report(directory: &Path) -> serde_json::Value {
    let result = timeout(Duration::from_secs(5), async {
        loop {
            let Ok(mut entries) = fs::read_dir(directory).await else {
                sleep(Duration::from_millis(10)).await;
                continue;
            };
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.extension().is_none_or(|extension| extension != "json") {
                    continue;
                }
                let Ok(bytes) = fs::read(&path).await else {
                    continue;
                };
                if let Ok(report) = serde_json::from_slice(&bytes) {
                    return report;
                }
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await;

    result.expect("performance report should be written")
}
