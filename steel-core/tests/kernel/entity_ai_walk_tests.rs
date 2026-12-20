//! Moved from `steel-kernel/src/entity/ai/walk/tests.rs` tests; they need vanilla content.

use glam::DVec3;
use std::sync::Weak;
use steel_core::behavior::{BlockStateBehaviorExt as _, init_behaviors};
use steel_core::entity::ai::path::{
    PathComputationType, PathType, PathfindingContext, PathfindingMalus,
};
use steel_core::entity::ai::walk::{
    MobPathSettings, WalkNodeEvaluator, WalkPathEvaluator,
    node_evaluator::{AcceptedNodeRequest, WalkNeighbors},
};
use steel_core::entity::entities::ChickenEntity;
use steel_core::entity::prelude::*;
use steel_core::world::LevelReader;
use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{BlockStateProperties, SlabType};
use steel_registry::{REGISTRY, init_vanilla_registry, vanilla_blocks, vanilla_entities};
use steel_utils::{BlockPos, BlockStateId, Direction, WorldAabb};
use steel_worldgen::density_functions::overworld::OverworldNoiseSettings;

#[test]
fn block_state_pathfindable_uses_behavior_overrides() {
    init_vanilla_registry();
    init_behaviors();

    let water = REGISTRY.blocks.get_default_state_id(&vanilla_blocks::WATER);
    let lava = REGISTRY.blocks.get_default_state_id(&vanilla_blocks::LAVA);
    let cactus = REGISTRY
        .blocks
        .get_default_state_id(&vanilla_blocks::CACTUS);
    let cocoa = REGISTRY.blocks.get_default_state_id(&vanilla_blocks::COCOA);
    let powder_snow = REGISTRY
        .blocks
        .get_default_state_id(&vanilla_blocks::POWDER_SNOW);
    let shallow_snow = vanilla_blocks::SNOW
        .default_state()
        .set_value(&BlockStateProperties::LAYERS, 4);
    let deep_snow = shallow_snow.set_value(&BlockStateProperties::LAYERS, 5);
    let oak_closed = vanilla_blocks::OAK_DOOR
        .default_state()
        .set_value(&BlockStateProperties::OPEN, false);
    let oak_open = oak_closed.set_value(&BlockStateProperties::OPEN, true);

    assert!(water.is_pathfindable(PathComputationType::Land));
    assert!(!lava.is_pathfindable(PathComputationType::Land));
    assert!(!cactus.is_pathfindable(PathComputationType::Land));
    assert!(!cocoa.is_pathfindable(PathComputationType::Land));
    assert!(!cocoa.is_pathfindable(PathComputationType::Air));
    assert!(!cocoa.is_pathfindable(PathComputationType::Water));
    assert!(powder_snow.is_pathfindable(PathComputationType::Land));
    assert!(shallow_snow.is_pathfindable(PathComputationType::Land));
    assert!(!deep_snow.is_pathfindable(PathComputationType::Land));
    assert!(!oak_closed.is_pathfindable(PathComputationType::Land));
    assert!(oak_open.is_pathfindable(PathComputationType::Air));
    assert!(!oak_open.is_pathfindable(PathComputationType::Water));
}
