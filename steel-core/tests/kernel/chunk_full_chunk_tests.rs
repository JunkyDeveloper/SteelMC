//! Full chunk block entity tests that need vanilla block entity factories.

use std::sync::{Arc, Weak};

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::BlockStateProperties;
use steel_registry::{init_vanilla_registry, vanilla_block_entity_types, vanilla_blocks};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, ChunkPos, Downcast as _};

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::entities::ComparatorBlockEntity;
use steel_core::block_entity::{
    BlockEntity as _, BlockEntityLifecycleExt as _, SharedBlockEntity, UnimplementedBlockEntity,
};
use steel_core::chunk::Chunk;
use steel_core::chunk::section::{ChunkSection, Sections};
use steel_core::test_support::internals::{
    full_chunk_ref, get_block_entity_immediate, promote_to_full,
};

fn test_chunk() -> Arc<Chunk> {
    let chunk = Arc::new(Chunk::new(
        Sections::from_owned(vec![ChunkSection::new_empty()].into_boxed_slice()),
        ChunkPos::new(0, 0),
        0,
        16,
        Weak::new(),
    ));
    let _ = promote_to_full(&chunk);
    chunk
}

#[test]
fn block_change_replaces_a_structurally_valid_unimplemented_entity_with_the_new_factory() {
    init_vanilla_registry();
    init_behaviors();
    let chunk_owner = test_chunk();
    let chunk = full_chunk_ref(&chunk_owner);
    let pos = BlockPos::new(1, 2, 3);
    let chest = vanilla_blocks::CHEST.default_state();
    let comparator = vanilla_blocks::COMPARATOR.default_state();
    assert!(
        chunk
            .set_block_state(pos, chest, UpdateFlags::UPDATE_NONE)
            .is_some()
    );
    let old: SharedBlockEntity = Arc::new(UnimplementedBlockEntity::new(
        &vanilla_block_entity_types::CHEST,
        Weak::new(),
        pos,
        chest,
    ));
    assert!(chunk.add_and_register_block_entity(Arc::clone(&old)));

    assert_eq!(
        chunk.set_block_state(pos, comparator, UpdateFlags::UPDATE_NONE),
        Some(chest)
    );
    let Some(replacement) = chunk.get_block_entity(pos) else {
        panic!("comparator behavior should create its concrete block entity");
    };
    assert!(old.is_removed());
    assert!(
        replacement
            .downcast_ref::<ComparatorBlockEntity>()
            .is_some()
    );
}

#[test]
fn same_block_property_change_preserves_entity_data_and_updates_cached_state() {
    init_vanilla_registry();
    init_behaviors();
    let chunk_owner = test_chunk();
    let chunk = full_chunk_ref(&chunk_owner);
    let pos = BlockPos::new(3, 2, 2);
    let comparator = vanilla_blocks::COMPARATOR.default_state();
    assert!(
        chunk
            .set_block_state(pos, comparator, UpdateFlags::UPDATE_NONE)
            .is_some()
    );
    let Some(original) = chunk.get_block_entity(pos) else {
        panic!("comparator placement should create its entity");
    };
    let Some(original_comparator) = original.downcast_ref::<ComparatorBlockEntity>() else {
        panic!("comparator should use its concrete entity");
    };
    original_comparator.set_output_signal(11);
    let powered = comparator.set_value(&BlockStateProperties::POWERED, true);

    assert_eq!(
        chunk.set_block_state(pos, powered, UpdateFlags::UPDATE_NONE),
        Some(comparator)
    );
    let Some(updated) = chunk.get_block_entity(pos) else {
        panic!("property update should retain the comparator entity");
    };
    assert!(Arc::ptr_eq(&original, &updated));
    assert_eq!(updated.get_block_state(), powered);
    assert_eq!(original_comparator.output_signal(), 11);
}

#[test]
fn insertion_rejects_an_entity_owned_by_another_chunk() {
    init_vanilla_registry();
    init_behaviors();
    let chunk_owner = test_chunk();
    let chunk = full_chunk_ref(&chunk_owner);
    let local_pos = BlockPos::new(0, 2, 0);
    let foreign_pos = BlockPos::new(16, 2, 0);
    let chest = vanilla_blocks::CHEST.default_state();
    assert!(
        chunk
            .set_block_state(local_pos, chest, UpdateFlags::UPDATE_NONE)
            .is_some()
    );
    let original = chunk
        .get_block_entity(local_pos)
        .expect("chest placement should create its entity");
    let foreign: SharedBlockEntity = Arc::new(UnimplementedBlockEntity::new(
        &vanilla_block_entity_types::CHEST,
        Weak::new(),
        foreign_pos,
        chest,
    ));

    assert!(!chunk.add_and_register_block_entity(foreign));
    let retained = chunk
        .get_block_entity(local_pos)
        .expect("foreign insertion should preserve the local entity");
    assert!(Arc::ptr_eq(&original, &retained));
    assert!(chunk.get_block_entity(foreign_pos).is_none());
}

#[test]
fn immediate_lookup_recovers_a_missing_implemented_entity() {
    init_vanilla_registry();
    init_behaviors();
    let chunk_owner = test_chunk();
    let chunk = full_chunk_ref(&chunk_owner);
    let pos = BlockPos::new(2, 3, 4);
    let sign = vanilla_blocks::OAK_SIGN.default_state();
    assert!(
        chunk
            .set_block_state(pos, sign, UpdateFlags::UPDATE_NONE)
            .is_some()
    );
    assert!(chunk.remove_block_entity(pos));
    assert!(chunk.get_block_entity(pos).is_none());

    let Some(recovered) = get_block_entity_immediate(&chunk, pos) else {
        panic!("immediate lookup should recreate the sign entity");
    };
    assert_eq!(recovered.get_block_state(), sign);
    assert!(!recovered.is_removed());
}
