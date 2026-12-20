//! Container lock tests that need vanilla barrels and comparators.

use std::sync::{Arc, Weak};

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::BlockStateProperties;
use steel_registry::item_stack::ItemStack;
use steel_registry::{init_vanilla_registry, vanilla_blocks, vanilla_items};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, ChunkPos, Direction};

use steel_core::behavior::{BLOCK_BEHAVIORS, init_behaviors};
use steel_core::block_entity::entities::BarrelBlockEntity;
use steel_core::block_entity::{SharedBlockEntity, init_block_entities};
use steel_core::inventory::container::Container;
use steel_core::inventory::lock::{ContainerLockGuard, ContainerRef};
use steel_core::inventory::slots::{NormalSlot, Slot as _};
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};
use steel_core::world::ScheduledTickAccess as _;

#[test]
fn block_entity_container_capability_is_independently_lockable() {
    init_vanilla_registry();
    let barrel = Arc::new(BarrelBlockEntity::new(
        Weak::new(),
        BlockPos::new(1, 2, 3),
        vanilla_blocks::BARREL.default_state(),
    ));
    let block_entity: SharedBlockEntity = Arc::<BarrelBlockEntity>::clone(&barrel);
    let Some(container_ref) = ContainerRef::from_block_entity(block_entity) else {
        panic!("barrel block entity should expose Container");
    };
    let id = container_ref.container_id();

    let guard =
        ContainerLockGuard::lock_all(&[&container_ref]).expect("container access should succeed");
    assert_eq!(guard.get(id).map(Container::get_container_size), Some(27));
}

#[test]
fn barrel_change_reenters_analog_read_without_holding_container_lock() {
    init_vanilla_registry();
    init_behaviors();
    init_block_entities();
    let world_fixture = fresh_test_world("barrel_comparator_reentry");
    let world = &world_fixture.world;
    let barrel_pos = BlockPos::new(8, 64, 8);
    let comparator_pos = barrel_pos.west();
    insert_ready_full_chunk(world, ChunkPos::from_block_pos(barrel_pos));
    assert!(world.set_block(
        comparator_pos.below(),
        vanilla_blocks::STONE.default_state(),
        UpdateFlags::UPDATE_NONE,
    ));
    assert!(world.set_block(
        barrel_pos,
        vanilla_blocks::BARREL.default_state(),
        UpdateFlags::UPDATE_NONE,
    ));
    let comparator_state = vanilla_blocks::COMPARATOR
        .default_state()
        .set_value(&BlockStateProperties::HORIZONTAL_FACING, Direction::East);
    assert!(world.set_block(comparator_pos, comparator_state, UpdateFlags::UPDATE_NONE,));
    assert!(!world.has_scheduled_block_tick(comparator_pos, &vanilla_blocks::COMPARATOR));

    let container_ref = ContainerRef::from_block_entity(
        world
            .get_block_entity(barrel_pos)
            .expect("barrel should create its block entity"),
    )
    .expect("barrel should expose a container capability");
    let slot = NormalSlot::new(container_ref.clone(), 0);
    let mut guard =
        ContainerLockGuard::lock_all(&[&container_ref]).expect("container access should succeed");
    slot.set_item(&mut guard, ItemStack::new(&vanilla_items::STONE));
    drop(guard);

    let analog = BLOCK_BEHAVIORS
        .get_behavior(&vanilla_blocks::BARREL)
        .get_analog_output_signal(
            world.get_block_state(barrel_pos),
            world.as_ref(),
            barrel_pos,
            Direction::West,
        )
        .expect("analog output");
    assert_eq!(analog, 1);
    assert!(
        world.has_scheduled_block_tick(comparator_pos, &vanilla_blocks::COMPARATOR),
        "barrel callback did not schedule the comparator despite analog output {analog}"
    );
}
