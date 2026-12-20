use std::sync::Arc;

use glam::DVec3;

use steel_macros::block_behavior;
use steel_registry::blocks::properties::{BedPart, BoolProperty, EnumProperty};
use steel_registry::blocks::{
    BlockRef, block_state_ext::BlockStateExt, properties::BlockStateProperties,
};
use steel_registry::{vanilla_blocks, vanilla_custom_stats, vanilla_damage_types};
use steel_utils::{
    BlockPos, BlockStateId, Direction, axis::Axis, translations, types::UpdateFlags,
};

use steel_kernel::{
    behavior::{
        BlockBehavior, BlockHitResult, BlockPlaceContext, BlockStateBehaviorExt as _,
        InteractionResult, InventoryAccess, PlacementSource,
    },
    entity::{Entity, ai::path::PathComputationType, damage::DamageSource, dismount_helper},
    player::Player,
    world::{ExplosionInteraction, ExplosionOptions, LevelReader, ScheduledTickAccess, World},
};

const BED_PART: &EnumProperty<BedPart> = &BlockStateProperties::BED_PART;
const FACING: &EnumProperty<Direction> = &BlockStateProperties::HORIZONTAL_FACING;
const OCCUPIED: &BoolProperty = &BlockStateProperties::OCCUPIED;
const EXPLOSION_RADIUS: f32 = 5.0;

/// Behavior for beds
///
/// TODO: Mirror vanilla `BedBlock.kickVillagerOutOfBed` once villager sleeping
/// entities exist.
#[block_behavior]
pub struct BedBlock {
    pub(super) block: BlockRef,
}

impl BedBlock {
    /// Creates a bed block behavior.
    #[must_use]
    pub const fn new(block: BlockRef) -> Self {
        Self { block }
    }

    pub(super) fn head_state_and_pos(
        &self,
        world: &Arc<World>,
        state: BlockStateId,
        pos: BlockPos,
    ) -> Option<(BlockStateId, BlockPos)> {
        let part = state.get_value(BED_PART);
        let other_pos = Self::neighbor_direction(part, state.get_value(FACING)).relative(pos);
        let other_state = world.get_block_state(other_pos);
        if other_state.get_block() != self.block || other_state.get_value(BED_PART) == part {
            return None;
        }

        match part {
            BedPart::Head => Some((state, pos)),
            BedPart::Foot => Some((other_state, other_pos)),
        }
    }

    /// Removes both halves and explodes at the head, used when the bed rule destroys beds on use.
    fn destroy_on_use(&self, head_state: BlockStateId, world: &Arc<World>, head_pos: BlockPos) {
        world.remove_block(head_pos, false);
        let foot_pos = head_state.get_value(FACING).opposite().relative(head_pos);
        if world.get_block_state(foot_pos).get_block() == self.block {
            world.remove_block(foot_pos, false);
        }

        let center = head_pos.get_center();
        let mut options =
            ExplosionOptions::new(center, EXPLOSION_RADIUS, ExplosionInteraction::Block);
        options.damage_source = Some(
            DamageSource::environment(&vanilla_damage_types::BAD_RESPAWN_POINT)
                .with_source_position(center),
        );
        options.fire = true;
        world.explode(options);
    }

    const fn neighbor_direction(part: BedPart, facing: Direction) -> Direction {
        match part {
            BedPart::Foot => facing,
            BedPart::Head => facing.opposite(),
        }
    }
}

impl BlockBehavior for BedBlock {
    fn get_state_for_placement(&self, context: &BlockPlaceContext<'_>) -> Option<BlockStateId> {
        let facing = context.horizontal_direction();
        let head_pos = facing.relative(context.place_pos());
        let head_state = context.world.get_block_state(head_pos);
        if !head_state.can_be_replaced(context)
            || !context.world.is_block_within_world_border(head_pos)
        {
            return None;
        }

        Some(self.block.default_state().set_value(FACING, facing))
    }

    fn is_pathfindable(
        &self,
        _state: BlockStateId,
        _computation_type: PathComputationType,
    ) -> bool {
        false
    }

    fn is_bed(&self) -> bool {
        true
    }

    fn get_sleep_height(
        &self,
        state: BlockStateId,
        _world: &dyn LevelReader,
        _pos: BlockPos,
    ) -> Option<f64> {
        let shape = state.get_static_outline_shape();
        (!shape.is_empty()).then(|| shape.max(Axis::Y))
    }

    fn player_will_destroy(
        &self,
        state: BlockStateId,
        world: &Arc<World>,
        pos: BlockPos,
        player: &Player,
    ) -> BlockStateId {
        if !player.has_infinite_materials() || state.get_value(BED_PART) != BedPart::Foot {
            return state;
        }

        let facing = state.get_value(FACING);
        let head_pos = Self::neighbor_direction(BedPart::Foot, facing).relative(pos);
        let head_state = world.get_block_state(head_pos);
        if head_state.get_block() != self.block || head_state.get_value(BED_PART) != BedPart::Head {
            return state;
        }

        world.set_block(
            head_pos,
            vanilla_blocks::AIR.default_state(),
            UpdateFlags::UPDATE_ALL | UpdateFlags::UPDATE_SUPPRESS_DROPS,
        );
        world.destroy_block_effect(head_pos, u32::from(head_state.0), Some(player.id()));
        state
    }

    fn update_shape(
        &self,
        state: BlockStateId,
        _world: &dyn ScheduledTickAccess,
        _pos: BlockPos,
        direction: Direction,
        _neighbor_pos: BlockPos,
        neighbor_state: BlockStateId,
    ) -> BlockStateId {
        let part = state.get_value(BED_PART);
        let facing = state.get_value(FACING);
        if direction != Self::neighbor_direction(part, facing) {
            return state;
        }

        if neighbor_state.get_block() == self.block && neighbor_state.get_value(BED_PART) != part {
            return state.set_value(OCCUPIED, neighbor_state.get_value(OCCUPIED));
        }

        vanilla_blocks::AIR.default_state()
    }

    fn set_placed_by(
        &self,
        state: BlockStateId,
        world: &Arc<World>,
        pos: BlockPos,
        _source: &PlacementSource<'_>,
    ) {
        let facing = state.get_value(FACING);
        let head_pos = facing.relative(pos);
        let head_state = state.set_value(BED_PART, BedPart::Head);

        world.set_block(head_pos, head_state, UpdateFlags::UPDATE_ALL);
    }

    fn use_without_item(
        &self,
        state: BlockStateId,
        world: &Arc<World>,
        pos: BlockPos,
        player: &Player,
        _hit_result: &BlockHitResult,
        _inv: &mut InventoryAccess,
    ) -> InteractionResult {
        let Some((head_state, head_pos)) = self.head_state_and_pos(world, state, pos) else {
            return InteractionResult::Consume;
        };

        let bed_rule = &world.dimension_type.bed_rule;
        if bed_rule.destroy_on_use {
            if let Some(message) = bed_rule.error_message {
                player.send_overlay_message(&message());
            }
            self.destroy_on_use(head_state, world, head_pos);
            return InteractionResult::SuccessServer;
        }

        if head_state.get_value(OCCUPIED) {
            // TODO: Mirror vanilla `kickVillagerOutOfBed`: find a sleeping
            // villager in this bed AABB and call `stopSleeping` once villager
            // sleeping exists.
            player.send_overlay_message(
                &translations::BLOCK_MINECRAFT_BED_OCCUPIED.msg().component(),
            );
            return InteractionResult::SuccessServer;
        }

        if let Err(problem) =
            player.start_sleep_in_bed(head_pos, bed_rule, &vanilla_custom_stats::SLEEP_IN_BED)
            && let Some(message) = problem.message()
        {
            player.send_overlay_message(message);
        }

        InteractionResult::SuccessServer
    }
}
