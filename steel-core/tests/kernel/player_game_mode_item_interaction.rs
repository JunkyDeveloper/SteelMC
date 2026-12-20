//! Item-on-block interaction tests that need vanilla block items.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{
    RegistryHolderSet,
    data_component_predicate::DataComponentMatchers,
    data_components::{AdventureModePredicate, BlockPredicate, vanilla_components::CAN_PLACE_ON},
    item_stack::ItemStack,
    items::item::BlockHitResult,
    vanilla_blocks, vanilla_items,
};
use steel_utils::{
    BlockPos, ChunkPos, Direction,
    types::{GameType, InteractionHand, UpdateFlags},
};

use steel_core::behavior::init_behaviors;
use steel_core::player::game_mode::use_item_on;
use steel_core::test_support::internals::restore_game_modes;
use steel_core::test_support::{TestPlayerBuilder, fresh_test_world, insert_ready_full_chunk};

#[test]
fn adventure_mode_requires_can_place_on_before_item_use() {
    let world_fixture = fresh_test_world("adventure_mode_can_place_on");
    let world = &world_fixture.world;
    init_behaviors();
    let pos = BlockPos::new(1, 64, 0);
    insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    assert!(world.set_block(
        pos,
        vanilla_blocks::STONE.default_state(),
        UpdateFlags::UPDATE_ALL,
    ));

    let player = TestPlayerBuilder::new(Arc::clone(world), "TestPlayer", 1).build();
    restore_game_modes(&player, GameType::Adventure, None);
    player
        .abilities
        .lock()
        .update_for_game_mode(GameType::Adventure);

    let hit_result = BlockHitResult {
        location: DVec3::new(1.5, 64.5, 0.5),
        direction: Direction::Up,
        block_pos: pos,
        miss: false,
        inside: false,
        world_border_hit: false,
    };

    player
        .inventory
        .lock()
        .set_selected_item(ItemStack::new(&vanilla_items::DIRT));
    assert!(!use_item_on(&player, world, InteractionHand::MainHand, &hit_result).consumes_action());
    assert_eq!(
        world.get_block_state(pos.above()),
        vanilla_blocks::AIR.default_state()
    );
    assert_eq!(player.inventory.lock().get_selected_item().count(), 1);

    let predicate = BlockPredicate::new(
        Some(RegistryHolderSet::Direct(vec![&vanilla_blocks::STONE])),
        None,
        None,
        DataComponentMatchers::ANY,
    );
    let can_place_on =
        AdventureModePredicate::new(vec![predicate]).expect("one block predicate is valid");
    let mut dirt = ItemStack::new(&vanilla_items::DIRT);
    dirt.set(CAN_PLACE_ON, can_place_on);
    player.inventory.lock().set_selected_item(dirt);

    assert!(use_item_on(&player, world, InteractionHand::MainHand, &hit_result).consumes_action());
    assert_eq!(
        world.get_block_state(pos.above()),
        vanilla_blocks::DIRT.default_state()
    );
    assert_eq!(player.inventory.lock().get_selected_item().count(), 0);
}
