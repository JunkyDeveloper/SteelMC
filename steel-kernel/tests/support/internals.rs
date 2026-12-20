//! Access to kernel internals for content crate tests.

use std::io;
use std::sync::{Arc, Weak};

use glam::DVec3;

use steel_protocol::packets::game::MapDecoration;
use steel_registry::blocks::BlockRef;
use steel_registry::data_components::DataComponentMap;
use steel_registry::entity_type::EntityTypeRef;
use steel_registry::world_clock::WorldClockRef;
use steel_utils::types::{GameType, UpdateFlags};
use steel_utils::{BlockPos, BlockStateId, ChunkPos};
use steel_worldgen::structure::{StructureReferenceMap, StructureStartMap};

use crate::block_entity::container_openers_counter::ContainerOpenersCounter;
use crate::block_entity::{BlockEntityBase, SharedBlockEntity};
use crate::chunk::Chunk;
use crate::chunk::chunk_holder::ChunkHolder;
use crate::chunk::chunk_map::ChunkMap;
use crate::chunk::chunk_ticket_manager::ChunkTicketLevel;
use crate::chunk::full_chunk::{FullChunkPromotion, FullChunkRef};
use crate::chunk::heightmap::ChunkHeightmaps;
use crate::chunk::light::ChunkLightData;
use crate::chunk::section::{ChunkSection, Sections};
use crate::chunk::status::ChunkStatus;
use crate::chunk_saver::{ChunkStorage, LoadedChunk, PersistentChunk, PreparedChunkSave};
use crate::entity::component::LivingEntityBase;
use crate::entity::entities::objects::vehicles::{AbstractMinecart, MinecartBehavior};
use crate::entity::layer::projectile::{Projectile, throwable};
use crate::entity::{ItemFrame, SharedEntity};
use crate::inventory::menu::MenuBehavior;
use crate::level_data::GameTimeSource;
use crate::loot::random_sequences::{DomainRandomSequences, RandomSequences};
use crate::maps::MapItemSavedData;
use crate::player::{Player, ResetReason};
use crate::server::Server;
use crate::server::jobs::ServerJobQueue;
use crate::server::worlds::WorldMap;
use crate::world::World;
use crate::world::tick_scheduler::{BlockTickList, FluidTickList, TickPriority};

pub fn restore_game_modes(player: &Player, current: GameType, previous: Option<GameType>) {
    player.restore_game_modes(current, previous);
}

pub fn set_player_world(player: &Player, world: Arc<World>) {
    player.set_world(world);
}

/// Adds `player` to `world` as an initial join.
pub fn add_player(world: &Arc<World>, player: Arc<Player>) -> bool {
    world.add_player(player, ResetReason::InitialJoin)
}

pub fn remove_player_for_world_change(world: &Arc<World>, player: &Arc<Player>) {
    world.remove_player_for_world_change(player);
}

pub fn advance_chunk_scheduling(world: &World) {
    world.chunk_map.advance_scheduling();
}

pub fn run_block_events(world: &Arc<World>) {
    world.run_block_events();
}

/// Runs one normal block-entity ticker pass.
pub fn tick_block_entities(world: &Arc<World>) {
    world.block_entity_tickers().tick(world, true);
}

pub fn accessible_entities(world: &World) -> Vec<SharedEntity> {
    world.entity_manager().get_accessible_entities()
}

pub fn set_clock_total_ticks(world: &World, clock: WorldClockRef, total_ticks: i64) -> Option<()> {
    world
        .level_data
        .write()
        .world_clocks_mut()
        .set_total_ticks(clock, total_ticks)
}

pub const fn full_chunk_common<'a>(chunk: &'a FullChunkRef<'_>) -> &'a Chunk {
    chunk.common()
}

pub fn stored_components(base: &BlockEntityBase) -> DataComponentMap {
    base.stored_components()
}

pub fn menu_data_slot(behavior: &MenuBehavior, index: usize) -> Option<i16> {
    behavior.get_data(index)
}

pub fn living_base_without_synced_data(entity_type: EntityTypeRef) -> LivingEntityBase {
    LivingEntityBase::without_synced_data(entity_type)
}

/// Runs the first-tick bubble column check a throwable projectile does before it moves.
pub fn handle_first_tick_bubble_column(projectile: &Projectile<'_>) {
    throwable::handle_first_tick_bubble_column(projectile);
}

/// Runs one old-minecart rail movement step for `minecart`.
pub fn minecart_move_along_track(minecart: &AbstractMinecart<'_>, world: &World) {
    MinecartBehavior::move_along_track(minecart, world);
}

/// Projects `(x, y, z)` onto the rail there or one block below, as old minecarts do.
#[must_use]
pub fn minecart_rail_pos(world: &World, x: f64, y: f64, z: f64) -> Option<DVec3> {
    MinecartBehavior::get_pos(world, x, y, z, None)
}

/// Returns how many block events wait in the world's queue.
#[must_use]
pub fn pending_block_event_count(world: &World) -> usize {
    world.block_events.lock().len()
}

/// Overrides the simulation ticket level `holder` reports, without touching tickets.
pub fn set_simulation_level(holder: &ChunkHolder, level: Option<ChunkTicketLevel>) {
    holder.set_simulation_level(level);
}

/// Returns the largest interaction range among the openers `counter` last saw.
#[must_use]
pub fn openers_max_interaction_range(counter: &ContainerOpenersCounter) -> f64 {
    counter.state.lock().max_interaction_range
}

/// Views a chunk already promoted to full as a [`FullChunkRef`].
#[must_use]
pub const fn full_chunk_ref(chunk: &Chunk) -> FullChunkRef<'_> {
    FullChunkRef::from_full_context(chunk)
}

/// Looks up the block entity at `pos`, recreating it if its block expects one.
#[must_use]
pub fn get_block_entity_immediate(
    chunk: &FullChunkRef<'_>,
    pos: BlockPos,
) -> Option<SharedBlockEntity> {
    chunk.get_block_entity_immediate(pos)
}

/// Promotes a proto chunk to full, as the generation pipeline's final stage does.
pub fn promote_to_full(chunk: &Chunk) -> FullChunkPromotion<'_> {
    chunk.promote_to_full()
}

/// Writes a block into a proto chunk through the generation path at `status`.
pub fn set_block_state_for_generation(
    chunk: &Chunk,
    status: ChunkStatus,
    pos: BlockPos,
    state: BlockStateId,
) -> Option<BlockStateId> {
    chunk.set_block_state_for_generation(status, pos, state, UpdateFlags::UPDATE_NONE)
}

/// Marks `pos` as waiting for a block entity, as generation does for new entity blocks.
pub fn set_pending_block_entity(chunk: &Chunk, pos: BlockPos) {
    chunk.set_pending_block_entity(pos);
}

/// Creates the pending block entity at `pos` if its factory supports it.
pub fn promote_pending_block_entity(chunk: &Chunk, pos: BlockPos) -> Option<SharedBlockEntity> {
    chunk.promote_pending_block_entity(pos)
}

/// Serializes `chunk` as it would be written at `status`; `None` when a clean chunk needs no save.
#[must_use]
pub fn prepare_chunk_save(
    chunk: &Chunk,
    status: ChunkStatus,
    runtime_entities: &[SharedEntity],
    force: bool,
) -> Option<PreparedChunkSave> {
    ChunkStorage::prepare_chunk_save(chunk, status, runtime_entities, force)
}

/// Rebuilds a chunk from saved data, as a region read does.
pub fn persistent_to_chunk(
    persistent: &PersistentChunk<'_>,
    pos: ChunkPos,
    status: ChunkStatus,
    min_y: i32,
    height: i32,
    level: Weak<World>,
) -> io::Result<LoadedChunk> {
    ChunkStorage::try_persistent_to_chunk(persistent, pos, status, min_y, height, level)
}

/// Binds each domain's random sequences to its worlds, as server startup does.
///
/// Keep the returned value alive while the worlds use their sequences.
pub async fn load_domain_random_sequences(worlds: &WorldMap) -> io::Result<impl Sized> {
    DomainRandomSequences::load(worlds).await
}

/// Returns the random sequences `world` is bound to.
#[must_use]
pub fn world_random_sequences(world: &World) -> Option<Arc<RandomSequences>> {
    world.random_sequences.read().clone()
}

/// Returns how many item frames currently show the map.
#[must_use]
pub fn map_frame_count(data: &MapItemSavedData) -> usize {
    data.frames.len()
}

/// Returns how many players the map tracks as carrying it.
#[must_use]
pub fn map_carrier_count(data: &MapItemSavedData) -> usize {
    data.carried_by.len()
}

/// Returns the map's tracked decorations with their keys.
#[must_use]
pub fn map_decorations(data: &MapItemSavedData) -> &[(String, MapDecoration)] {
    &data.decorations
}

/// Updates the map markers of the map `frame` holds, as the frame's tick does.
pub fn synchronize_map_frame(frame: &dyn ItemFrame) {
    MapItemSavedData::synchronize_frame(frame);
}

/// Queues the ticket a player standing in chunk `pos` holds.
pub fn queue_player_ticket_add(chunk_map: &ChunkMap, pos: ChunkPos, player_id: uuid::Uuid) {
    let _ = chunk_map.queue_test_player_ticket_add(pos, player_id);
}

/// Queues the removal of the ticket a player in chunk `pos` held.
pub fn queue_player_ticket_remove(chunk_map: &ChunkMap, pos: ChunkPos, player_id: uuid::Uuid) {
    let _ = chunk_map.queue_test_player_ticket_remove(pos, player_id);
}

/// Wakes `player` up as vanilla's `stopSleepInBed` does.
pub fn stop_sleep_in_bed(player: &Player, forceful_wakeup: bool, update_level_list: bool) {
    player.stop_sleep_in_bed(forceful_wakeup, update_level_list);
}

/// Holds `world`'s loot save barrier, so new loot generation waits until the guard drops.
pub async fn hold_loot_save_barrier(world: &World) -> tokio::sync::OwnedRwLockWriteGuard<()> {
    let lifecycle = Arc::clone(&world.loot_lifecycle.read());
    lifecycle.save_barrier().await
}

/// Swaps the job queue `world` schedules loot generation on, returning the previous one.
pub fn replace_loot_jobs(world: &World, jobs: Weak<ServerJobQueue>) -> Weak<ServerJobQueue> {
    std::mem::replace(&mut *world.loot_jobs.write(), jobs)
}

/// Registers `player` as online on `server`, as login completion does.
pub fn add_online_player(server: &Server, player: Arc<Player>) -> bool {
    server.online_players.insert(player)
}

/// Starts saving every player whose connection closed, as the server tick does.
pub fn start_player_disconnect_saves(server: &Arc<Server>, saves: &mut tokio::task::JoinSet<()>) {
    server.start_player_disconnect_saves(saves);
}

/// A game time source that follows `primary`'s clock, for another world in its domain.
#[must_use]
pub fn derived_game_time(primary: &World) -> GameTimeSource {
    GameTimeSource::Derived(Arc::clone(&primary.game_time))
}

/// Moves `player` between worlds of its domain, skipping the server's world-change checks.
pub fn change_world_within_domain(
    player: &Arc<Player>,
    transition: &crate::portal::TeleportTransition,
) -> bool {
    player.change_world_within_domain(transition)
}

/// Publishes a Full chunk holder at `pos` the way a finished load does, so readiness
/// reconciliation activates it; `postprocessing` holds packed offsets per section.
pub fn insert_active_full_holder(
    world: &Arc<World>,
    pos: ChunkPos,
    load_level: ChunkTicketLevel,
    postprocessing: Vec<Vec<u16>>,
) -> Arc<ChunkHolder> {
    insert_active_full_holder_with_ticks(
        world,
        pos,
        load_level,
        postprocessing,
        BlockTickList::new(),
    )
}

/// Like [`insert_active_full_holder`], with saved block ticks restored into the chunk.
pub fn insert_active_full_holder_with_ticks(
    world: &Arc<World>,
    pos: ChunkPos,
    load_level: ChunkTicketLevel,
    postprocessing: Vec<Vec<u16>>,
    block_ticks: BlockTickList,
) -> Arc<ChunkHolder> {
    let min_y = world.chunk_map.world_gen_context.min_y();
    let height = world.chunk_map.world_gen_context.height();
    let sections = (0..height / 16)
        .map(|_| ChunkSection::new_empty())
        .collect::<Vec<_>>()
        .into_boxed_slice();
    let chunk = Chunk::from_full_disk(
        Sections::from_owned(sections),
        pos,
        min_y,
        height,
        Arc::downgrade(world),
        block_ticks,
        FluidTickList::new(),
        0,
        ChunkHeightmaps::new(min_y, height),
        postprocessing,
        StructureStartMap::default(),
        StructureReferenceMap::default(),
        ChunkLightData::for_valid_world_height(min_y, height),
    );
    let simulation_level = load_level.is_entity_ticking().then_some(load_level);
    let holder = Arc::new(ChunkHolder::new_with_full_publications(
        pos,
        load_level,
        simulation_level,
        min_y,
        height,
        Arc::downgrade(&world.chunk_map.full_publications),
    ));
    holder.insert_chunk(chunk, ChunkStatus::Full);
    let _ = world.chunk_map.chunks.insert_sync(pos, Arc::clone(&holder));
    holder
}

/// Reconciles ticking readiness after Full publications, returning whether the ticking
/// snapshot changed, or `None` when the neighborhood state is inconsistent.
pub fn reconcile_ticking_readiness(world: &World) -> Option<bool> {
    world.chunk_map.reconcile_ticking_readiness(&[]).ok()
}

/// Returns the positions of active block entity tickers in ticking order.
#[must_use]
pub fn active_block_entity_ticker_positions(world: &World) -> Vec<BlockPos> {
    world.block_entity_tickers().active_positions()
}

/// Returns how many block entity tickers `world` has registered, active or staged.
#[must_use]
pub fn registered_block_entity_ticker_count(world: &World) -> usize {
    world.block_entity_tickers().registered_len()
}

/// Runs the holder's pending generation post-processing, returning how many positions it updated.
pub fn post_process_generation(holder: &ChunkHolder) -> Option<usize> {
    holder.post_process_generation().ok()
}

/// Sets the ticket level of chunk `pos`, returning the holder at that level.
pub fn update_chunk_level(
    world: &World,
    pos: ChunkPos,
    level: Option<ChunkTicketLevel>,
) -> Option<Arc<ChunkHolder>> {
    world.chunk_map.update_chunk_level(pos, level)
}

/// Rebuilds the set of chunks the world tick visits.
pub fn rebuild_ticking_chunk_snapshot(world: &World) {
    let _ = world.chunk_map.rebuild_ticking_chunk_snapshot();
}

/// Runs one pass of the chunk map's unload pipeline.
pub fn process_unloads(world: &World) {
    world.chunk_map.process_unloads();
}

/// Returns whether chunk `pos` is still waiting in the unload pipeline.
#[must_use]
pub fn is_chunk_unloading(world: &World, pos: ChunkPos) -> bool {
    world.chunk_map.unloading_chunks.contains_sync(&pos)
}

/// Releases the tickers of block entities whose chunks finished unloading.
pub fn finish_block_entity_unloads(world: &World) {
    world.chunk_map.finish_block_entity_unloads();
}

/// Returns whether chunk `pos` still owns registered block or fluid ticks.
#[must_use]
pub fn has_registered_full_chunk_ticks(world: &World, pos: ChunkPos) -> bool {
    world.has_registered_full_chunk_ticks(pos)
}

/// Returns whether the world's scheduled tick index still holds a head for chunk `pos`.
#[must_use]
pub fn has_indexed_scheduled_tick_head(world: &World, pos: ChunkPos) -> bool {
    world.has_indexed_scheduled_tick_head(pos)
}

/// Schedules a normal-priority block tick in `chunk` at game tick `trigger_tick`.
pub fn schedule_chunk_block_tick(
    chunk: FullChunkRef<'_>,
    pos: BlockPos,
    block: BlockRef,
    trigger_tick: i64,
) {
    chunk.schedule_block_tick(pos, block, trigger_tick, TickPriority::Normal, 0);
}

/// Marks `chunk` clean, as a completed save does.
pub fn clear_chunk_dirty(chunk: FullChunkRef<'_>) {
    let _ = chunk.common().take_dirty();
}

/// Loads the chunk containing `pos` from the world's storage and returns its block entity.
pub async fn load_saved_block_entity(
    world: &Arc<World>,
    pos: BlockPos,
) -> io::Result<Option<SharedBlockEntity>> {
    let map = &world.chunk_map;
    let loaded = map
        .storage
        .load_chunk(
            ChunkPos::from_block_pos(pos),
            world.get_min_y(),
            world.get_height(),
            Arc::downgrade(world),
            &map.chunk_encoding_pool,
        )
        .await?;
    Ok(loaded.and_then(|loaded| loaded.chunk.get_block_entity(pos)))
}
