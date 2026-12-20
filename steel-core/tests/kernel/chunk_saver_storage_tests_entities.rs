//! Chunk save tests that need vanilla item frames and block entity factories.

use std::sync::{Arc, Weak};

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::data_components::vanilla_components::MAP_ID;
use steel_registry::item_stack::ItemStack;
use steel_registry::{REGISTRY, vanilla_blocks, vanilla_entities, vanilla_items};
use steel_utils::types::{InteractionHand, UpdateFlags};
use steel_utils::{BlockPos, ChunkPos, Direction, WorldAabb};

use steel_core::behavior::{BlockHitResult, ITEM_BEHAVIORS, InteractionResult, UseOnContext};
use steel_core::bootstrap::init_globals;
use steel_core::chunk::Chunk;
use steel_core::chunk::section::{ChunkSection, Sections};
use steel_core::chunk::status::ChunkStatus;
use steel_core::entity::prelude::*;
use steel_core::entity::{ItemFrame, next_entity_id};
use steel_core::maps::MapItemSavedData;
use steel_core::test_support::internals::{
    full_chunk_ref, persistent_to_chunk, prepare_chunk_save, promote_to_full,
    set_block_state_for_generation, set_pending_block_entity,
};
use steel_core::test_support::{TestPlayerBuilder, fresh_test_world, insert_ready_full_chunk};

#[test]
fn placed_glow_item_frame_keeps_its_map_through_chunk_save_and_load() {
    init_globals();

    let fixture = fresh_test_world("glow_frame_reload");
    let world = &fixture.world;
    let support = BlockPos::new(8, 64, 8);
    let direction = Direction::East;
    let attachment = support.relative(direction);
    let pos = ChunkPos::from_block_pos(attachment);
    let holder = insert_ready_full_chunk(world, pos);
    assert!(world.set_block(
        support,
        vanilla_blocks::STONE.default_state(),
        UpdateFlags::UPDATE_NONE,
    ));

    let player = TestPlayerBuilder::new(Arc::clone(world), "FrameTester", next_entity_id()).build();
    let hand = InteractionHand::MainHand;
    let frame_item = &*vanilla_items::GLOW_ITEM_FRAME;
    player
        .inventory
        .lock()
        .set_item_in_hand(hand, ItemStack::new(frame_item));
    let mut context = UseOnContext::new(
        &player,
        hand,
        BlockHitResult {
            location: support.get_center(),
            direction,
            block_pos: support,
            miss: false,
            inside: false,
            world_border_hit: false,
        },
        world,
        Arc::clone(&player.inventory),
    );
    assert_eq!(
        ITEM_BEHAVIORS.get_behavior(frame_item).use_on(&mut context),
        InteractionResult::Success
    );
    assert!(player.inventory.lock().get_item_in_hand(hand).is_empty());
    let frames = world.get_entities_in_aabb_matching(
        &WorldAabb::of_size(attachment.get_center(), 1.0, 1.0, 1.0),
        |entity| entity.entity_type() == &vanilla_entities::GLOW_ITEM_FRAME,
    );
    let [placed_frame] = frames.as_slice() else {
        panic!("using the item should place one glow frame");
    };
    let map = MapItemSavedData::create_filled_map(world, support.x(), support.z(), 0, true, false);
    let map_id = *map.get(MAP_ID).expect("filled map ID");
    player.inventory.lock().set_item_in_hand(hand, map);
    assert_eq!(
        placed_frame.interact(&player, hand, DVec3::ZERO),
        InteractionResult::Success
    );

    let chunk = holder.try_chunk(ChunkStatus::Full).expect("ready chunk");
    let prepared = prepare_chunk_save(chunk, ChunkStatus::Full, &frames, true)
        .expect("full chunk should prepare for saving");
    assert_eq!(prepared.persistent.entities.len(), 1);
    let loaded = persistent_to_chunk(
        &prepared.persistent,
        pos,
        ChunkStatus::Full,
        holder.min_y(),
        holder.height(),
        Weak::new(),
    )
    .expect("saved chunk should load");
    let [entity] = loaded.pending_entities.as_slice() else {
        panic!("glow item frame should survive chunk load");
    };
    assert_eq!(entity.entity_type(), &vanilla_entities::GLOW_ITEM_FRAME);
    let loaded_frame = entity
        .cast::<dyn ItemFrame>()
        .expect("loaded item frame behavior");
    assert_eq!(loaded_frame.block_position(), attachment);
    assert_eq!(loaded_frame.direction(), direction);
    let item = loaded_frame.item();
    assert!(item.is(&vanilla_items::FILLED_MAP));
    assert_eq!(item.get(MAP_ID), Some(&map_id));
}

#[test]
fn proto_block_entities_roundtrip_and_promote_to_full_chunk() {
    init_globals();

    let pos = ChunkPos::new(0, 0);
    let block_pos = BlockPos::new(3, 4, 5);
    let proto = Chunk::new(
        Sections::from_owned(vec![ChunkSection::new_empty()].into_boxed_slice()),
        pos,
        0,
        16,
        Weak::new(),
    );
    let barrel = REGISTRY
        .blocks
        .get_default_state_id(&vanilla_blocks::BARREL);
    set_block_state_for_generation(&proto, ChunkStatus::Features, block_pos, barrel);
    set_pending_block_entity(&proto, block_pos);

    assert_eq!(proto.pending_block_entity_positions(), [block_pos]);

    let chunk = proto;
    let Some(prepared) = prepare_chunk_save(&chunk, ChunkStatus::Features, &[], false) else {
        panic!("dirty proto chunk should prepare for saving");
    };
    assert_eq!(prepared.persistent.block_entities.len(), 1);
    assert!(prepared.persistent.block_entities[0].entity_type.is_none());

    let loaded = persistent_to_chunk(
        &prepared.persistent,
        pos,
        ChunkStatus::Features,
        0,
        16,
        Weak::new(),
    )
    .expect("saved chunk should load");
    let loaded_proto = loaded.chunk;
    assert_eq!(loaded_proto.pending_block_entity_positions(), [block_pos]);

    let full_ref = promote_to_full(&loaded_proto).chunk;
    assert!(full_ref.get_block_entities().is_empty());
    assert_eq!(full_ref.pending_block_entity_positions(), [block_pos]);

    let Some(full_save) = prepare_chunk_save(&loaded_proto, ChunkStatus::Full, &[], true) else {
        panic!("forced full-chunk save should retain the pending marker");
    };
    assert_eq!(full_save.persistent.block_entities.len(), 1);
    assert!(full_save.persistent.block_entities[0].entity_type.is_none());
    let loaded = persistent_to_chunk(
        &full_save.persistent,
        pos,
        ChunkStatus::Full,
        0,
        16,
        Weak::new(),
    )
    .expect("saved chunk should load");
    let loaded_full = loaded.chunk;
    let loaded_full = full_chunk_ref(&loaded_full);
    assert!(loaded_full.get_block_entities().is_empty());
    assert_eq!(loaded_full.pending_block_entity_positions(), [block_pos]);
    assert!(loaded_full.get_block_entity(block_pos).is_some());
    assert_eq!(loaded_full.pending_block_entity_positions().len(), 0);
}
