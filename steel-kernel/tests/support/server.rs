//! Server-level harness: test servers, packet-recording players and command execution.

use std::cell::Cell;
use std::env::temp_dir;
use std::io::Cursor;
use std::path::PathBuf;
use std::slice;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use text_components::TextComponent;
use tokio::runtime::Builder;
use tokio::time::sleep;
use uuid::Uuid;

use steel_protocol::packet_traits::{CompressionInfo, EncodedPacket};
use steel_registry::init_vanilla_registry;
use steel_registry::packets::play::C_SYSTEM_CHAT;
use steel_utils::codec::VarInt;
use steel_utils::locks::SyncMutex;
use steel_utils::serial::ReadFrom;
use steel_utils::{ChunkPos, Identifier};

use super::{
    TestPlayerBuilder, fresh_test_world_in_domain, insert_ready_full_chunk, test_runtime_config,
};
use crate::behavior::init_behaviors;
use crate::command::execution::{
    CommandExecutionContext, CommandResultCallback, CommandSource, ExecutionStop,
};
use crate::command::sender::CommandSender;
use crate::config::ResolvedDomainConfig;
use crate::entity::prelude::*;
use crate::entity::{init_entities, next_entity_id};
use crate::permission::{
    PermissionMetadataSet, PermissionSet, PermissionSubjectIndex, PermissionSubjectState,
};
use crate::player::connection::NetworkConnection;
use crate::player::player_data::PersistentPlayerData;
use crate::player::{Player, PlayerConnection, ResetReason};
use crate::portal::WorldEntry;
use crate::server::{Server, test_server_with_worlds_and_config};
use crate::world::{World, WorldGameTickTimings};

struct CapturingConnection {
    sent_packets: Arc<SyncMutex<Vec<EncodedPacket>>>,
    closed: AtomicBool,
    disconnect_reason: Arc<SyncMutex<Option<TextComponent>>>,
}

impl NetworkConnection for CapturingConnection {
    fn compression(&self) -> Option<CompressionInfo> {
        None
    }

    fn send_encoded(&self, packet: EncodedPacket) {
        self.sent_packets.lock().push(packet);
    }

    fn send_encoded_bundle(&self, packets: Vec<EncodedPacket>) {
        self.sent_packets.lock().extend(packets);
    }

    fn disconnect_with_reason(&self, reason: TextComponent) {
        *self.disconnect_reason.lock() = Some(reason);
        self.close();
    }

    fn tick(&self) {}

    fn latency(&self) -> i32 {
        0
    }

    fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }
}

#[must_use]
pub fn test_storage_root(name: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    temp_dir().join(format!("steel-server-{name}-{unique}"))
}

pub async fn test_server(
    world: Arc<World>,
    player_permission_states: PermissionSubjectIndex,
) -> Result<Arc<Server>, String> {
    test_server_with_max_players(world, player_permission_states, 1).await
}

pub async fn test_server_with_max_players(
    world: Arc<World>,
    player_permission_states: PermissionSubjectIndex,
    max_players: u32,
) -> Result<Arc<Server>, String> {
    let domain = ResolvedDomainConfig {
        name: world.domain().to_owned(),
        default_world: world.key.clone(),
        worlds: vec![world.key.clone()],
    };
    test_server_with_worlds_and_config(
        domain.name.clone(),
        slice::from_ref(&domain),
        slice::from_ref(&world),
        player_permission_states,
        test_runtime_config(max_players),
    )
    .await
}

pub async fn test_server_with_worlds(
    default_domain: String,
    domains: &[ResolvedDomainConfig],
    loaded_worlds: &[Arc<World>],
    player_permission_states: PermissionSubjectIndex,
) -> Result<Arc<Server>, String> {
    test_server_with_worlds_and_config(
        default_domain,
        domains,
        loaded_worlds,
        player_permission_states,
        test_runtime_config(1),
    )
    .await
}

/// Where a player's saved location in the target domain is.
pub const SAVED_POS: [f64; 3] = [8.5, 70.0, 8.5];

/// A server with the domains `source` and `target`, of one world each.
pub struct TwoDomains<'a> {
    pub source: &'a Arc<World>,
    pub target: &'a Arc<World>,
    pub server: Arc<Server>,
    tick: Cell<u64>,
}

impl TwoDomains<'_> {
    /// Runs `test` against a fresh server whose worlds have their origin chunk loaded. `key`
    /// keeps each test's worlds apart.
    pub fn run(key: &'static str, test: impl AsyncFnOnce(&TwoDomains<'_>)) {
        init_vanilla_registry();
        init_entities();
        init_behaviors();
        let source = fresh_test_world_in_domain("source", key);
        let target = fresh_test_world_in_domain("target", key);
        for world in [&source.world, &target.world] {
            insert_ready_full_chunk(world, ChunkPos::new(0, 0));
        }
        let Ok(runtime) = Builder::new_current_thread().enable_all().build() else {
            panic!("test runtime should initialize");
        };
        runtime.block_on(async {
            let domains = [&source.world, &target.world].map(|world| ResolvedDomainConfig {
                name: world.domain().to_owned(),
                default_world: world.key.clone(),
                worlds: vec![world.key.clone()],
            });
            let worlds = [Arc::clone(&source.world), Arc::clone(&target.world)];
            let server = test_server_with_worlds(
                "source".to_owned(),
                &domains,
                &worlds,
                PermissionSubjectIndex::new(),
            )
            .await;
            let Ok(server) = server else {
                panic!("test server should initialize");
            };
            test(&TwoDomains {
                source: &source.world,
                target: &target.world,
                server,
                tick: Cell::new(0),
            })
            .await;
        });
    }

    /// Adds a player with `uuid` to the source world.
    pub fn join_source(&self, uuid: u128) -> Arc<Player> {
        let (player, _) = test_player_with_uuid_and_packets(
            &self.server,
            Arc::clone(self.source),
            Uuid::from_u128(uuid),
            "TestPlayer",
            next_entity_id(),
        );
        assert!(self.server.online_players.insert(Arc::clone(&player)));
        assert!(
            self.source
                .add_player(Arc::clone(&player), ResetReason::InitialJoin)
        );
        let _ = player.mark_joined_world();
        player
    }

    /// Makes `player` an operator and returns a command source for it.
    pub fn operator_source(&self, player: &Arc<Player>) -> CommandSource {
        let op_group = self.server.permissions.op_group();
        self.server.player_permission_states.write().set(
            player.gameprofile.id(),
            PermissionSubjectState::new(vec![op_group.clone()], PermissionSet::new()),
        );
        player.set_permission_state(
            vec![op_group],
            PermissionSet::new(),
            PermissionMetadataSet::new(),
            PermissionSet::new(),
            PermissionMetadataSet::new(),
        );
        CommandSource::new(
            CommandSender::Player(Arc::clone(player)),
            Arc::clone(&self.server),
        )
    }

    /// Saved data for `player` at [`SAVED_POS`] in the target world.
    pub fn saved_in_target(&self, player: &Player) -> PersistentPlayerData {
        let mut saved = PersistentPlayerData::from_player(player);
        saved.world = self.target.key.to_string();
        saved.entity.pos = SAVED_POS;
        saved
    }

    pub async fn save_target_data(&self, player: &Player, data: &PersistentPlayerData) {
        let saved = self
            .server
            .player_data_storage
            .save_domain_data("target", player.gameprofile.id(), data)
            .await;
        if let Err(error) = saved {
            panic!("target-domain data should save: {error}");
        }
    }

    /// Queues `player`'s entry into the target world and processes the domain switch request.
    pub fn queue_target_entry(&self, player: &Arc<Player>, entry: WorldEntry) {
        let queued =
            self.server
                .queue_player_world_selection(Arc::clone(player), self.target, entry);
        if let Err(error) = queued {
            panic!("the world selection should queue: {error}");
        }
        self.server.process_domain_switches();
    }

    /// Processes queued domain switches and ticks until every job has finished.
    pub async fn run_domain_switches(&self) {
        self.server.process_domain_switches();
        assert!(
            self.tick_until(|| self.server.jobs.is_empty()).await,
            "the jobs should finish"
        );
    }

    /// Advances chunk scheduling and server jobs until `done` holds; `false` if it never does.
    pub async fn tick_until(&self, mut done: impl FnMut() -> bool) -> bool {
        for _ in 0..10_000 {
            let tick = self.tick.get() + 1;
            self.tick.set(tick);
            self.source.chunk_map.advance_scheduling();
            self.target.chunk_map.advance_scheduling();
            self.server.tick_jobs(tick, true);
            if done() {
                return true;
            }
            sleep(Duration::from_millis(1)).await;
        }
        false
    }
}

pub fn test_player_with_connection(
    server: &Arc<Server>,
    world: Arc<World>,
    name: &str,
    entity_id: i32,
    connection: Arc<PlayerConnection>,
) -> Arc<Player> {
    TestPlayerBuilder::new(world, name, entity_id)
        .connection(connection)
        .server(server)
        .build()
}

pub struct TestConnectionHandles {
    pub connection: Arc<PlayerConnection>,
    pub sent_packets: Arc<SyncMutex<Vec<EncodedPacket>>>,
    pub disconnect_reason: Arc<SyncMutex<Option<TextComponent>>>,
}

#[must_use]
pub fn test_connection() -> TestConnectionHandles {
    let sent_packets = Arc::new(SyncMutex::new(Vec::new()));
    let disconnect_reason = Arc::new(SyncMutex::new(None));
    let connection = Arc::new(PlayerConnection::Other(Box::new(CapturingConnection {
        sent_packets: Arc::clone(&sent_packets),
        closed: AtomicBool::new(false),
        disconnect_reason: Arc::clone(&disconnect_reason),
    })));
    TestConnectionHandles {
        connection,
        sent_packets,
        disconnect_reason,
    }
}

pub fn test_player_with_packets(
    server: &Arc<Server>,
    world: Arc<World>,
    name: &str,
    entity_id: i32,
) -> (Arc<Player>, Arc<SyncMutex<Vec<EncodedPacket>>>) {
    let TestConnectionHandles {
        connection,
        sent_packets,
        ..
    } = test_connection();
    let player = test_player_with_connection(server, world, name, entity_id, connection);
    (player, sent_packets)
}

pub fn test_player_with_uuid_and_packets(
    server: &Arc<Server>,
    world: Arc<World>,
    uuid: Uuid,
    name: &str,
    entity_id: i32,
) -> (Arc<Player>, Arc<SyncMutex<Vec<EncodedPacket>>>) {
    let TestConnectionHandles {
        connection,
        sent_packets,
        ..
    } = test_connection();
    let player = TestPlayerBuilder::new(world, name, entity_id)
        .uuid(uuid)
        .connection(connection)
        .server(server)
        .build();
    (player, sent_packets)
}

#[must_use]
pub fn decode_system_chat(packet: &EncodedPacket) -> TextComponent {
    let mut cursor = Cursor::new(packet.encoded_data.as_slice());
    let packet_length = VarInt::read(&mut cursor);
    assert!(packet_length.is_ok(), "packet length should decode");
    let packet_id = VarInt::read(&mut cursor);
    let Ok(packet_id) = packet_id else {
        panic!("packet id should decode");
    };
    assert_eq!(packet_id.0, C_SYSTEM_CHAT, "packet should be system chat");
    let component = TextComponent::read(&mut cursor);
    let Ok(component) = component else {
        panic!("system chat component should decode");
    };
    component
}

/// Parses `command` for `source` and runs it to completion on `server`.
pub fn run_command(server: &Server, source: CommandSource, command: &str) {
    let chain = {
        let dispatcher = server.command_dispatcher.read();
        let parse = dispatcher.parse(command, source.clone());
        dispatcher.context_chain(parse)
    };
    let chain = match chain {
        Ok(chain) => chain,
        Err(error) => panic!("{command} should parse: {error}"),
    };
    let mut execution = CommandExecutionContext::for_source(&source);
    execution.queue_initial_command(chain, source, CommandResultCallback::empty());
    assert!(matches!(execution.run(), ExecutionStop::Completed));
}

#[must_use]
pub fn packet_id(packet: &EncodedPacket) -> i32 {
    let mut cursor = Cursor::new(packet.encoded_data.as_slice());
    assert!(
        VarInt::read(&mut cursor).is_ok(),
        "packet length should decode"
    );
    match VarInt::read(&mut cursor) {
        Ok(packet_id) => packet_id.0,
        Err(error) => panic!("packet id should decode: {error}"),
    }
}

#[must_use]
pub fn packet_payload(packet: &EncodedPacket, expected_id: i32) -> Vec<u8> {
    let mut cursor = Cursor::new(packet.encoded_data.as_slice());
    assert!(
        VarInt::read(&mut cursor).is_ok(),
        "packet length should decode"
    );
    let Ok(packet_id) = VarInt::read(&mut cursor) else {
        panic!("packet id should decode");
    };
    assert_eq!(packet_id.0, expected_id);
    packet.encoded_data.as_slice()[cursor.position() as usize..].to_vec()
}

pub fn packet_payloads(packets: &SyncMutex<Vec<EncodedPacket>>, expected_id: i32) -> Vec<Vec<u8>> {
    packets
        .lock()
        .iter()
        .filter(|packet| packet_id(packet) == expected_id)
        .map(|packet| packet_payload(packet, expected_id))
        .collect()
}

#[must_use]
pub fn decode_text_component(payload: &[u8]) -> TextComponent {
    let mut cursor = Cursor::new(payload);
    let Ok(component) = TextComponent::read(&mut cursor) else {
        panic!("title component should decode");
    };
    assert_eq!(cursor.position() as usize, payload.len());
    component
}

/// Adds `player` to `world` and to the server's online players, as a completed join does.
pub fn join_test_player(server: &Server, world: &Arc<World>, player: &Arc<Player>) {
    assert!(world.add_player(Arc::clone(player), ResetReason::InitialJoin));
    assert!(server.online_players.insert(Arc::clone(player)));
    let _ = player.mark_joined_world();
    player.set_client_loaded(true);
}

/// Returns whether `command` parses into an executable chain for `source`.
pub fn command_parses(server: &Server, source: &CommandSource, command: &str) -> bool {
    let dispatcher = server.command_dispatcher.read();
    let parse = dispatcher.parse(command, source.clone());
    dispatcher.context_chain(parse).is_ok()
}

impl TwoDomains<'_> {
    /// Returns whether any domain switch is queued.
    pub fn has_pending_domain_switches(&self) -> bool {
        !self.server.pending_domain_switches.lock().is_empty()
    }

    /// Takes the newest queued domain switch, settles it on `player` and returns its entry.
    pub fn take_pending_entry(&self, player: &Player) -> Option<WorldEntry> {
        let request = self.server.pending_domain_switches.lock().pop()?;
        assert!(player.finish_domain_switch(request.pending_token));
        assert!(player.finish_pending_world_change(request.pending_token));
        Some(request.entry)
    }
}

/// Returns a console command source on `server`.
pub fn console_source(server: &Arc<Server>) -> CommandSource {
    CommandSource::new(CommandSender::Console, Arc::clone(server))
}

/// Runs one normal-speed tick of `server`'s job system.
pub fn tick_server_jobs(server: &Arc<Server>, tick_count: u64) {
    server.tick_jobs(tick_count, false);
}

/// Waits until no loot generation in `world` can still change saved state.
pub async fn loot_save_barrier(world: &World) {
    let lifecycle = Arc::clone(&world.loot_lifecycle.read());
    drop(lifecycle.save_barrier().await);
}

/// Redirects `server`'s `/perf` reports into `directory`.
pub fn set_perf_results_dir(server: &Server, directory: PathBuf) {
    server.perf.set_results_dir(directory);
}

/// Feeds one tick sample to `server`'s `/perf` recorder.
///
/// Returns whether the sample completed the recording window.
pub fn record_perf_tick(
    server: &Server,
    total: Duration,
    world: &Identifier,
    timings: WorldGameTickTimings,
) -> bool {
    server.perf.record_tick(total, [(world, timings)]).is_some()
}

/// Returns whether `player` is registered in `world`.
pub fn world_contains_player(world: &World, player: &Player) -> bool {
    world.contains_player(player)
}
