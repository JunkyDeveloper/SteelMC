//! Proto chunk block entity tests that need vanilla block entity factories.

use std::sync::Weak;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{init_vanilla_registry, vanilla_blocks};
use steel_utils::{BlockPos, ChunkPos};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::init_block_entities;
use steel_core::chunk::Chunk;
use steel_core::chunk::section::{ChunkSection, Sections};
use steel_core::chunk::status::ChunkStatus;
use steel_core::test_support::internals::{
    promote_pending_block_entity, promote_to_full, set_block_state_for_generation,
    set_pending_block_entity,
};

#[test]
fn pending_proto_entity_promotes_without_running_live_lifecycle() {
    init_vanilla_registry();
    init_behaviors();
    init_block_entities();
    let proto = Chunk::new(
        Sections::from_owned(vec![ChunkSection::new_empty()].into_boxed_slice()),
        ChunkPos::new(0, 0),
        0,
        16,
        Weak::new(),
    );
    let pos = BlockPos::new(3, 4, 5);
    let sign = vanilla_blocks::OAK_SIGN.default_state();
    assert!(set_block_state_for_generation(&proto, ChunkStatus::Empty, pos, sign).is_some());
    set_pending_block_entity(&proto, pos);

    assert!(promote_pending_block_entity(&proto, pos).is_some());
    assert_eq!(proto.pending_block_entity_positions().len(), 0);
}

#[test]
fn dummy_factory_outcomes_keep_proto_and_full_stage_semantics() {
    init_vanilla_registry();
    init_behaviors();
    let proto = Chunk::new(
        Sections::from_owned(vec![ChunkSection::new_empty()].into_boxed_slice()),
        ChunkPos::new(0, 0),
        0,
        16,
        Weak::new(),
    );
    let moving_pos = BlockPos::new(2, 4, 5);
    let chest_pos = BlockPos::new(3, 4, 5);
    let unimplemented_pos = BlockPos::new(4, 4, 5);
    assert!(
        set_block_state_for_generation(
            &proto,
            ChunkStatus::Empty,
            moving_pos,
            vanilla_blocks::MOVING_PISTON.default_state()
        )
        .is_some()
    );
    assert!(
        set_block_state_for_generation(
            &proto,
            ChunkStatus::Empty,
            chest_pos,
            vanilla_blocks::CHEST.default_state()
        )
        .is_some()
    );
    assert!(
        set_block_state_for_generation(
            &proto,
            ChunkStatus::Empty,
            unimplemented_pos,
            vanilla_blocks::COPPER_CHEST.default_state()
        )
        .is_some()
    );
    set_pending_block_entity(&proto, moving_pos);
    set_pending_block_entity(&proto, chest_pos);
    set_pending_block_entity(&proto, unimplemented_pos);

    assert!(promote_pending_block_entity(&proto, moving_pos).is_none());
    assert!(promote_pending_block_entity(&proto, chest_pos).is_some());
    assert!(promote_pending_block_entity(&proto, unimplemented_pos).is_none());
    let pending = proto.pending_block_entity_positions();
    assert!(pending.contains(&moving_pos));
    assert!(!pending.contains(&chest_pos));
    assert!(pending.contains(&unimplemented_pos));

    let full = promote_to_full(&proto).chunk;
    assert!(full.get_block_entity(moving_pos).is_none());
    assert!(!full.pending_block_entity_positions().contains(&moving_pos));
    assert!(full.get_block_entity(chest_pos).is_some());
    assert!(!full.pending_block_entity_positions().contains(&chest_pos));
    assert!(full.get_block_entity(unimplemented_pos).is_none());
    assert!(
        full.pending_block_entity_positions()
            .contains(&unimplemented_pos)
    );
}
