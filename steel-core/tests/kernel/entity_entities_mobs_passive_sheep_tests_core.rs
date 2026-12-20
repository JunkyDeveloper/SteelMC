//! Sheep tests that need vanilla dye item behaviors.

use std::sync::{Arc, Weak};

use glam::DVec3;

use steel_registry::item_stack::ItemStack;
use steel_registry::{DyeColor, vanilla_entities, vanilla_items};
use steel_utils::types::InteractionHand;

use steel_core::behavior::{ITEM_BEHAVIORS, InteractionResult};
use steel_core::bootstrap::init_globals;
use steel_core::entity::entities::SheepEntity;
use steel_core::entity::prelude::*;
use steel_core::test_support::{TestPlayerBuilder, fresh_test_world};

fn sheep(id: i32) -> Arc<SheepEntity> {
    SheepEntity::new(&vanilla_entities::SHEEP, id, DVec3::ZERO, Weak::new())
}

#[test]
fn dye_recolors_an_unsheared_sheep_and_is_used_up() {
    init_globals();
    let world_fixture = fresh_test_world("sheep_dye");
    let player = TestPlayerBuilder::new(Arc::clone(&world_fixture.world), "Dyer", 2).build();
    let sheep = sheep(1);
    let mut dye = ItemStack::new(&vanilla_items::RED_DYE);

    let result = ITEM_BEHAVIORS
        .get_behavior(&vanilla_items::RED_DYE)
        .interact_living_entity(
            &mut dye,
            &player,
            &sheep.living(),
            InteractionHand::MainHand,
        );
    assert_eq!(result, InteractionResult::Success);
    assert_eq!(sheep.color(), DyeColor::Red);
    assert!(dye.is_empty());

    sheep.set_sheared(true);
    let mut blue = ItemStack::new(&vanilla_items::BLUE_DYE);
    let result = ITEM_BEHAVIORS
        .get_behavior(&vanilla_items::BLUE_DYE)
        .interact_living_entity(
            &mut blue,
            &player,
            &sheep.living(),
            InteractionHand::MainHand,
        );
    assert_eq!(result, InteractionResult::Pass);
    assert_eq!(sheep.color(), DyeColor::Red);
}
