//! Player tests that need vanilla block behaviors.

use std::sync::Arc;

use glam::DVec3;

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::BlockStateProperties;
use steel_registry::data_component_predicate::DataComponentMatchers;
use steel_registry::data_components::vanilla_components::CAN_BREAK;
use steel_registry::data_components::{AdventureModePredicate, BlockPredicate};
use steel_registry::item_stack::ItemStack;
use steel_registry::stat::{Stat, vanilla_stat_types};
use steel_registry::{
    RegistryHolderSet, init_vanilla_registry, vanilla_blocks, vanilla_custom_stats,
    vanilla_entities, vanilla_items, vanilla_world_clocks,
};
use steel_utils::types::{GameType, UpdateFlags};
use steel_utils::{BlockPos, ChunkPos, Direction};

use steel_core::behavior::init_behaviors;
use steel_core::entity::entities::EndermiteEntity;
use steel_core::entity::prelude::*;
use steel_core::entity::{SharedEntity, next_entity_id};
use steel_core::player::game_mode::block_breaking::BlockBreakAction;
use steel_core::player::{BedSleepingProblem, Player};
use steel_core::test_support::internals::{
    restore_game_modes, set_clock_total_ticks, stop_sleep_in_bed,
};
use steel_core::test_support::{
    TestPlayerBuilder, fresh_loaded_test_world, fresh_test_world, insert_ready_full_chunk,
};
use steel_core::world::World;

/// Overworld clock time deep enough into the night to sleep.
const NIGHT_TIME: i64 = 18_000;

fn test_player(world: Arc<World>) -> Arc<Player> {
    let player = TestPlayerBuilder::new(world, "TestPlayer", 1).build();
    player.set_client_loaded(true);
    player
}

fn used_count(player: &Player, stat: &Stat) -> i32 {
    player
        .stats()
        .into_iter()
        .find_map(|(key, count)| (&key == stat).then_some(count))
        .unwrap_or(0)
}

#[test]
fn block_action_restriction_precedes_redstone_ore_attack() {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_test_world("redstone_ore_block_action_restriction");
    let world = &world_fixture.world;
    let pos = BlockPos::new(1, 64, 0);
    insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    assert!(world.set_block(
        pos,
        vanilla_blocks::REDSTONE_ORE.default_state(),
        UpdateFlags::UPDATE_ALL,
    ));

    let player = test_player(Arc::clone(world));
    player.base().set_position_local(DVec3::new(1.0, 64.0, 0.0));

    for game_mode in [GameType::Spectator, GameType::Adventure] {
        restore_game_modes(&player, game_mode, None);
        player.abilities.lock().update_for_game_mode(game_mode);
        player.block_breaking.lock().handle_block_break_action(
            &player,
            world,
            pos,
            BlockBreakAction::Start,
            Direction::Up,
        );
        assert!(
            !world
                .get_block_state(pos)
                .get_value(&BlockStateProperties::LIT)
        );
    }

    let predicate = BlockPredicate::new(
        Some(RegistryHolderSet::Direct(vec![
            &vanilla_blocks::REDSTONE_ORE,
        ])),
        None,
        None,
        DataComponentMatchers::ANY,
    );
    let can_break =
        AdventureModePredicate::new(vec![predicate]).expect("one block predicate is valid");
    let mut tool = ItemStack::new(&vanilla_items::DIAMOND_PICKAXE);
    tool.set(CAN_BREAK, can_break);
    player.inventory.lock().set_selected_item(tool);

    player.block_breaking.lock().handle_block_break_action(
        &player,
        world,
        pos,
        BlockBreakAction::Start,
        Direction::Up,
    );
    assert!(
        world
            .get_block_state(pos)
            .get_value(&BlockStateProperties::LIT)
    );
}

#[test]
fn shears_lose_durability_on_short_grass_but_not_fire() {
    init_vanilla_registry();
    init_behaviors();

    let world_fixture = fresh_test_world("shears_mine_short_grass_and_fire");
    let world = &world_fixture.world;
    let pos = BlockPos::new(8, 64, 8);
    insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    assert!(world.set_block(
        pos.below(),
        vanilla_blocks::DIRT.default_state(),
        UpdateFlags::UPDATE_ALL,
    ));

    let player = test_player(Arc::clone(world));
    player.base().set_position_local(DVec3::new(8.5, 64.0, 8.5));
    player
        .inventory
        .lock()
        .set_selected_item(ItemStack::new(&vanilla_items::SHEARS));

    let shears_used = vanilla_stat_types::ITEM_USED.get(&vanilla_items::SHEARS);
    for (block, expected_uses) in [
        (&vanilla_blocks::SHORT_GRASS, 1),
        (&vanilla_blocks::FIRE, 2),
    ] {
        let state = block.default_state();
        assert!(world.set_block(pos, state, UpdateFlags::UPDATE_ALL));
        assert_eq!(world.get_block_state(pos), state);

        player.block_breaking.lock().handle_block_break_action(
            &player,
            world,
            pos,
            BlockBreakAction::Start,
            Direction::Up,
        );

        assert!(world.get_block_state(pos).is_air());
        assert_eq!(
            player
                .inventory
                .lock()
                .get_selected_item()
                .get_damage_value(),
            1,
            "unexpected shears damage after breaking {}",
            block.key,
        );
        assert_eq!(
            used_count(&player, &shears_used),
            expected_uses,
            "unexpected shears use count after breaking {}",
            block.key,
        );
    }
}

#[test]
fn monster_prevents_rest_blocks_sleeping_near_a_bed() {
    init_vanilla_registry();
    init_behaviors();
    let world_fixture = fresh_loaded_test_world("monster_prevents_rest");
    let world = &world_fixture.world;
    set_clock_total_ticks(world, &vanilla_world_clocks::OVERWORLD, NIGHT_TIME)
        .expect("overworld clock");
    let bed_pos = BlockPos::new(8, 65, 8);
    assert!(world.set_block(
        bed_pos,
        vanilla_blocks::WHITE_BED.default_state(),
        UpdateFlags::UPDATE_ALL,
    ));
    let player = test_player(Arc::clone(world));
    player.base().set_position_local(DVec3::new(8.5, 65.0, 8.5));

    assert!(
        player
            .start_sleep_in_bed(
                bed_pos,
                &world.dimension_type.bed_rule,
                &vanilla_custom_stats::SLEEP_IN_BED
            )
            .is_ok()
    );
    assert!(player.living().is_sleeping());
    stop_sleep_in_bed(&player, false, false);

    let endermite: SharedEntity = EndermiteEntity::new(
        &vanilla_entities::ENDERMITE,
        next_entity_id(),
        DVec3::new(11.0, 65.0, 8.0),
        Arc::downgrade(world),
    );
    world
        .try_add_entity(Arc::clone(&endermite))
        .expect("test endermite should attach to the loaded chunk");

    let result = player.start_sleep_in_bed(
        bed_pos,
        &world.dimension_type.bed_rule,
        &vanilla_custom_stats::SLEEP_IN_BED,
    );
    assert!(
        matches!(result, Err(BedSleepingProblem::NotSafe(_))),
        "a monster nearby must yield the not-safe problem, got {result:?}"
    );
    assert!(!player.living().is_sleeping());
}
