use std::sync::Arc;

use steel_macros::block_behavior;
use steel_registry::vanilla_block_tags::BlockTag;
use steel_registry::{vanilla_damage_types, vanilla_mob_effects};
use steel_utils::types::Difficulty;
use steel_utils::{BlockPos, BlockStateId, Direction};

use super::{BlockRef, default_surviving_state, survives_on_tag};
use crate::blocks::vegetation::vegetation_block::survival_update_shape;
use steel_kernel::behavior::BlockPlaceContext;
use steel_kernel::entity::EntityCast as _;
use steel_kernel::entity::Living;
use steel_kernel::entity::damage::DamageSource;
use steel_kernel::entity::{Entity, InsideBlockEffectCollector, MobEffectInstance};
use steel_kernel::world::{LevelReader, ScheduledTickAccess};
use steel_kernel::{behavior::block::BlockBehavior, world::World};

/// Behavior for wither roses.
#[block_behavior]
pub struct WitherRoseBlock {
    block: BlockRef,
}

impl WitherRoseBlock {
    /// Creates a new wither rose block behavior.
    #[must_use]
    pub const fn new(block: BlockRef) -> Self {
        Self { block }
    }
}

impl BlockBehavior for WitherRoseBlock {
    fn can_survive(&self, _state: BlockStateId, world: &dyn LevelReader, pos: BlockPos) -> bool {
        survives_on_tag(world, pos, BlockTag::SUPPORTS_WITHER_ROSE)
    }
    fn update_shape(
        &self,
        state: BlockStateId,
        world: &dyn ScheduledTickAccess,
        pos: BlockPos,
        _direction: Direction,
        _neighbor_pos: BlockPos,
        _neighbor_state: BlockStateId,
    ) -> BlockStateId {
        survival_update_shape(self, state, world, pos)
    }
    fn get_state_for_placement(&self, context: &BlockPlaceContext<'_>) -> Option<BlockStateId> {
        default_surviving_state(self.block, self, context)
    }
    fn entity_inside(
        &self,
        _state: BlockStateId,
        world: &Arc<World>,
        _pos: BlockPos,
        entity: &dyn Entity,
        _effect_collector: &mut InsideBlockEffectCollector,
        _is_precise: bool,
    ) {
        if world.difficulty() == Difficulty::Peaceful {
            return;
        }
        let Some(living_entity) = entity.cast::<Living<'_>>() else {
            return;
        };
        if living_entity.is_invulnerable_to(
            world,
            &DamageSource::environment(&vanilla_damage_types::WITHER),
        ) {
            return;
        }
        living_entity.add_mob_effect(MobEffectInstance::with_duration(
            vanilla_mob_effects::WITHER,
            40,
            0,
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use steel_registry::blocks::block_state_ext::BlockStateExt as _;
    use steel_registry::{
        vanilla_blocks, vanilla_damage_types, vanilla_entities, vanilla_mob_effects,
    };
    use steel_utils::BlockPos;
    use steel_utils::types::Difficulty;

    use super::WitherRoseBlock;
    use steel_kernel::behavior::{block::BlockBehavior as _, init_behaviors};
    use steel_kernel::entity::prelude::*;
    use steel_kernel::entity::{Entity, InsideBlockEffectCollector};
    use steel_kernel::test_support::{TestLivingEntity, fresh_test_world, test_world};

    fn assert_f32_close(left: f32, right: f32) {
        assert!(
            (left - right).abs() <= f32::EPSILON,
            "expected {left} to equal {right}"
        );
    }

    #[test]
    fn wither_rose_effect_ticks_vanilla_wither_damage() {
        let world = test_world();
        init_behaviors();
        let entity = TestLivingEntity::new_in_world(1, &vanilla_entities::PLAYER, world);

        apply_wither_rose_effect(world, &entity);

        let effect = entity
            .living()
            .mob_effect(vanilla_mob_effects::WITHER)
            .expect("wither rose should apply Wither");
        assert_eq!(effect.duration(), 40);
        assert_eq!(effect.amplifier(), 0);

        entity.living().tick_mob_effects();

        assert_f32_close(entity.living().health(), 19.0);
        assert_eq!(
            entity.damage_type_keys(),
            vec![vanilla_damage_types::WITHER.key.clone()]
        );
        assert_eq!(
            entity
                .living()
                .mob_effect(vanilla_mob_effects::WITHER)
                .expect("Wither should remain active")
                .duration(),
            39
        );
    }

    #[test]
    fn wither_rose_respects_difficulty_invulnerability_and_effect_immunity() {
        let peaceful_world_fixture = fresh_test_world("wither_rose_peaceful");
        let peaceful_world = &peaceful_world_fixture.world;
        peaceful_world.set_difficulty(Difficulty::Peaceful);
        let peaceful_entity =
            TestLivingEntity::new_in_world(1, &vanilla_entities::PLAYER, peaceful_world);
        apply_wither_rose_effect(peaceful_world, &peaceful_entity);
        assert!(
            !peaceful_entity
                .living()
                .has_mob_effect(vanilla_mob_effects::WITHER)
        );

        let world = test_world();
        let invulnerable = TestLivingEntity::new_in_world(1, &vanilla_entities::PLAYER, world);
        invulnerable.set_invulnerable(true);
        apply_wither_rose_effect(world, &invulnerable);
        assert!(
            !invulnerable
                .living()
                .has_mob_effect(vanilla_mob_effects::WITHER)
        );

        let effect_immune =
            TestLivingEntity::new_in_world(1, &vanilla_entities::PLAYER, world).rejecting_wither();
        apply_wither_rose_effect(world, &effect_immune);
        assert!(
            !effect_immune
                .living()
                .has_mob_effect(vanilla_mob_effects::WITHER)
        );
    }

    fn apply_wither_rose_effect(world: &Arc<steel_kernel::world::World>, entity: &dyn Entity) {
        let behavior = WitherRoseBlock::new(&vanilla_blocks::WITHER_ROSE);
        behavior.entity_inside(
            vanilla_blocks::WITHER_ROSE.default_state(),
            world,
            BlockPos::ZERO,
            entity,
            &mut InsideBlockEffectCollector::new(),
            false,
        );
    }
}
