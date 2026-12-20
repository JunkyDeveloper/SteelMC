//! Menu tests that need vanilla block entity containers.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::item_stack::ItemStack;
use steel_registry::{init_vanilla_registry, vanilla_blocks, vanilla_items};
use steel_utils::ChunkPos;
use steel_utils::types::UpdateFlags;

use steel_core::behavior::init_behaviors;
use steel_core::block_entity::init_block_entities;
use steel_core::chunk::{Chunk, status::ChunkStatus};
use steel_core::entity::prelude::*;
use steel_core::inventory::lock::{ContainerLockGuard, ContainerRef};
use steel_core::inventory::menu::{MenuBuilder, kinds::BasicKind};
use steel_core::test_support::{TestPlayerBuilder, fresh_test_world, insert_ready_full_chunk};

#[test]
fn draining_a_block_entity_slot_marks_its_chunk_dirty() {
    init_vanilla_registry();
    init_behaviors();
    init_block_entities();
    let world_fixture = fresh_test_world("persistent_menu_drain");
    let world = &world_fixture.world;
    let pos = steel_utils::BlockPos::new(0, 64, 0);
    let holder = insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    assert!(world.set_block(
        pos,
        vanilla_blocks::BARREL.default_state(),
        UpdateFlags::UPDATE_NONE,
    ));
    let container = ContainerRef::from_block_entity(
        world
            .get_block_entity(pos)
            .expect("barrel should create its block entity"),
    )
    .expect("barrel should expose a container");
    {
        let mut guard =
            ContainerLockGuard::lock_all(&[&container]).expect("container access should succeed");
        assert!(guard.set_item(
            container.container_id(),
            0,
            ItemStack::new(&vanilla_items::STONE),
        ));
    }
    holder
        .try_chunk(ChunkStatus::Full)
        .expect("full chunk should remain loaded")
        .clear_dirty();

    let player = TestPlayerBuilder::new(Arc::clone(world), "DrainTester", 1).build();
    player.base().set_position_local(DVec3::new(0.5, 64.0, 0.5));
    let mut builder = MenuBuilder::new(None, 1);
    let drained = builder.section(container, 1);
    builder.drain(drained);
    let mut menu = builder.build(BasicKind {});

    menu.removed(&player);

    assert!(
        holder
            .try_chunk(ChunkStatus::Full)
            .is_some_and(Chunk::is_dirty)
    );
}
