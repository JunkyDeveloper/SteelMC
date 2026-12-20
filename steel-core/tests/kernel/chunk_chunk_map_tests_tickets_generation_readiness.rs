//! Chunk map readiness tests that need vanilla ticking block entities and shape updates.

use std::sync::Arc;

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

use steel_registry::blocks::properties::BlockStateProperties;

use steel_core::chunk::Chunk;
use steel_core::test_support::internals::{
    active_block_entity_ticker_positions, full_chunk_common, insert_active_full_holder,
    post_process_generation, reconcile_ticking_readiness,
};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};
use steel_core::world::LevelReader as _;

#[test]
fn full_load_activation_uses_packed_chunk_position_order() {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_test_world("packed_full_activation_order");
    let world = &world_fixture.world;
    let first_chunk = ChunkPos::new(0, 0);
    let second_chunk = ChunkPos::new(1, 0);
    let first_sign = BlockPos::new(1, 64, 1);
    let second_sign = BlockPos::new(17, 64, 1);

    let second = insert_active_full_holder(
        world,
        second_chunk,
        ChunkTicketLevel::FULL_CHUNK,
        Vec::new(),
    );
    let Some(second) = second.try_full_chunk() else {
        panic!("inserted second chunk should remain Full");
    };
    add_test_sign(second, second_sign);

    let first =
        insert_active_full_holder(world, first_chunk, ChunkTicketLevel::FULL_CHUNK, Vec::new());
    let Some(first) = first.try_full_chunk() else {
        panic!("inserted first chunk should remain Full");
    };
    add_test_sign(first, first_sign);

    reconcile_ticking_readiness(world).expect("the Full publications should reconcile");

    assert_eq!(
        active_block_entity_ticker_positions(world),
        [first_sign, second_sign]
    );
}

#[test]
fn postprocessing_preserves_a_face_supported_across_a_chunk_boundary() {
    init_vanilla_registry();
    init_behaviors();
    let fixture = fresh_test_world("postprocessing_cross_chunk_face");
    let world = &fixture.world;
    let pos = BlockPos::new(15, 64, 7);
    let chunk_pos = ChunkPos::from_block_pos(pos);
    let relative_y = (pos.y() - world.get_min_y()) as usize;
    let mut offsets = vec![Vec::new(); (world.get_height() / 16) as usize];
    offsets[relative_y / 16].push(Chunk::pack_postprocessing_offset(pos));
    let holder = insert_active_full_holder(world, chunk_pos, ChunkTicketLevel::FULL_CHUNK, offsets);
    let chunk = holder
        .try_full_chunk()
        .expect("post-processing fixture should be Full");
    let support = insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos.east()));
    let support_chunk = support
        .try_full_chunk()
        .expect("support fixture should be Full");
    full_chunk_common(&support_chunk)
        .sections
        .set_relative_block(0, relative_y, 7, vanilla_blocks::STONE.default_state());

    let east_face = vanilla_blocks::GLOW_LICHEN
        .default_state()
        .set_value(&BlockStateProperties::EAST, true);
    let two_faces = east_face.set_value(&BlockStateProperties::WEST, true);
    full_chunk_common(&chunk)
        .sections
        .set_relative_block(15, relative_y, 7, two_faces);

    assert_eq!(
        post_process_generation(&holder).expect("post-processing should finish"),
        1
    );
    assert_eq!(world.get_block_state(pos), east_face);
}
