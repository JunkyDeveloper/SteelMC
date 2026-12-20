use std::{io::Cursor, sync::Arc};

use glam::DVec3;
use simdnbt::{borrow::read_compound, owned::NbtCompound};

use steel_registry::{
    data_components::vanilla_components::MAP_ID, init_vanilla_registry, item_stack::ItemStack,
    vanilla_blocks, vanilla_damage_types, vanilla_dimension_types::THE_NETHER, vanilla_entities,
    vanilla_items,
};
use steel_utils::{
    BlockPos, ChunkPos, Direction,
    types::{InteractionHand, UpdateFlags},
};

use super::MapItemSavedData;
use crate::{
    behavior::{ITEM_BEHAVIORS, InteractionResult, UseItemContext, init_behaviors},
    bootstrap::init_globals,
    chunk::{chunk_request::ChunkTicketKind, status::ChunkStatus},
    entity::{
        HangingEntity, ItemFrame, SharedEntity, damage::DamageSource, entities::ItemFrameEntity,
        prelude::*,
    },
    inventory::container::Container,
    player::Player,
    test_support::{
        TestPlayerBuilder, TestWorld, advance_test_game_time_to, fresh_test_world,
        fresh_test_world_with_dimension_type, insert_ready_full_chunk,
    },
};






fn map_item_fixture(name: &'static str) -> (TestWorld, Arc<Player>) {
    init_vanilla_registry();
    init_behaviors();
    let fixture = fresh_test_world(name);
    let player = TestPlayerBuilder::new(Arc::clone(&fixture.world), "Cartographer", 1).build();
    (fixture, player)
}


#[test]
fn exploration_saved_data_keeps_the_original_item_type_and_count() {
    let (fixture, _) = map_item_fixture("exploration_map_item_type");
    let mut stack = ItemStack::with_count(&vanilla_items::DIAMOND, 3);
    MapItemSavedData::apply_new_saved_data(&fixture.world, &mut stack, 17, -25, 2, true, true);
    assert!(stack.is(&vanilla_items::DIAMOND));
    assert_eq!(stack.count(), 3);
    assert!(MapItemSavedData::get_saved_data(&fixture.world, &stack).is_some());
}
