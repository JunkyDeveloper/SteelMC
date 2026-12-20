//! Vanilla server explosion orchestration.

use std::sync::Arc;

use glam::DVec3;
use rustc_hash::FxHashMap;

use steel_registry::vanilla_game_rules::MOB_GRIEFING;
use steel_registry::{vanilla_entities, vanilla_game_events};
use steel_utils::BlockPos;
use steel_utils::random::{Random as _, legacy_random::LegacyRandom};

use super::{
    BlockInteraction, Explosion, ExplosionDamageCalculator, ImmutableExplosionBlockCalculator,
    SelectedDamageCalculator,
};
use crate::entity::EntityCast as _;
use crate::entity::Living;
use crate::entity::damage::DamageSource;
use crate::entity::{Entity, SharedEntity};
use crate::world::World;
use crate::world::game_event::GameEventContext;

mod block_effects;
mod block_rays;
mod entity_effects;
mod exposure;

#[cfg(any(test, feature = "test-support"))]
pub use exposure::{ExplosionExposureProbe, exposure_is_descending};

const SMALL_EXPLOSION_RADIUS: f32 = 2.0;

pub(super) struct ServerExplosion<'a> {
    world: &'a Arc<World>,
    fire: bool,
    block_interaction: BlockInteraction,
    center: DVec3,
    source: Option<SharedEntity>,
    indirect_source: Option<SharedEntity>,
    radius: f32,
    damage_source: DamageSource,
    damage_calculator: SelectedDamageCalculator<'a>,
    immutable_block_calculator: Option<&'a dyn ImmutableExplosionBlockCalculator>,
    pub(super) hit_players: FxHashMap<i32, DVec3>,
}

impl<'a> ServerExplosion<'a> {
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the Vanilla ServerExplosion construction boundary"
    )]
    pub(super) fn new(
        world: &'a Arc<World>,
        source: Option<SharedEntity>,
        damage_source: Option<DamageSource>,
        damage_calculator: Option<&'a dyn ExplosionDamageCalculator>,
        immutable_block_calculator: Option<&'a dyn ImmutableExplosionBlockCalculator>,
        center: DVec3,
        radius: f32,
        fire: bool,
        block_interaction: BlockInteraction,
    ) -> Self {
        let indirect_source = source.as_ref().and_then(|source| {
            if source.is_type::<Living<'_>>() {
                Some(Arc::clone(source))
            } else {
                source.explosion_indirect_source()
            }
        });
        let damage_source = damage_source
            .unwrap_or_else(|| DamageSource::explosion(source.clone(), indirect_source.clone()));
        let damage_calculator = match (damage_calculator, &source) {
            (Some(calculator), _) => SelectedDamageCalculator::Custom(calculator),
            (None, Some(source)) => SelectedDamageCalculator::Entity(Arc::clone(source)),
            (None, None) => SelectedDamageCalculator::Default,
        };
        Self {
            world,
            fire,
            block_interaction,
            center,
            source,
            indirect_source,
            radius,
            damage_source,
            damage_calculator,
            immutable_block_calculator,
            hit_players: FxHashMap::default(),
        }
    }

    pub(super) fn explode(&mut self) -> usize {
        self.world.game_event_at(
            &vanilla_game_events::EXPLODE,
            self.center,
            &GameEventContext::new(self.source.as_deref(), None),
        );
        // Live randomness is scoped to each blast rather than stored on the world.
        let mut random = LegacyRandom::from_seed(rand::random());
        let mut affected = self.calculate_exploded_positions(|| random.next_f32());
        self.hurt_entities();
        if self.interacts_with_blocks() {
            self.interact_with_blocks(&mut affected, &mut random);
        }
        if self.fire {
            self.create_fire(&affected, &mut random);
        }
        affected.len()
    }

    fn interacts_with_blocks(&self) -> bool {
        self.block_interaction != BlockInteraction::Keep
    }

    pub(super) fn is_small(&self) -> bool {
        self.radius < SMALL_EXPLOSION_RADIUS || !self.interacts_with_blocks()
    }
}

impl Explosion for ServerExplosion<'_> {
    fn world(&self) -> &Arc<World> {
        self.world
    }

    fn damage_source(&self) -> &DamageSource {
        &self.damage_source
    }

    fn block_interaction(&self) -> BlockInteraction {
        self.block_interaction
    }

    fn indirect_source_entity(&self) -> Option<&dyn Entity> {
        self.indirect_source.as_deref()
    }

    fn direct_source_entity(&self) -> Option<&dyn Entity> {
        self.source.as_deref()
    }

    fn radius(&self) -> f32 {
        self.radius
    }

    fn center(&self) -> DVec3 {
        self.center
    }

    fn can_trigger_blocks(&self) -> bool {
        if self.block_interaction != BlockInteraction::TriggerBlock {
            return false;
        }
        let is_breeze_charge = self
            .source
            .as_ref()
            .is_some_and(|source| source.entity_type() == &vanilla_entities::BREEZE_WIND_CHARGE);
        !is_breeze_charge || self.world.get_game_rule(&MOB_GRIEFING)
    }

    fn should_affect_blocklike_entities(&self) -> bool {
        let is_wind_charge = self.source.as_ref().is_some_and(|source| {
            source.entity_type() == &vanilla_entities::BREEZE_WIND_CHARGE
                || source.entity_type() == &vanilla_entities::WIND_CHARGE
        });
        !is_wind_charge
            && (self.world.get_game_rule(&MOB_GRIEFING)
                || self.block_interaction.should_affect_blocklike_entities())
    }
}

/// Block positions one server explosion visited, in vanilla order.
#[cfg(any(test, feature = "test-support"))]
pub struct ExplosionBlockOrder {
    /// Exploded positions in the order the rays produced them.
    pub iteration: Vec<BlockPos>,
    /// Exploded positions in the order block callbacks ran.
    pub callbacks: Vec<BlockPos>,
    /// For the immutable-ray path, whether the world had a complete block region for its rays.
    pub immutable_region_complete: Option<bool>,
}

/// Runs only the block phase of a destroy-with-decay explosion, sampling ray
/// jitter and drops from `random`.
///
/// Rays use `immutable_calculator` when given, otherwise `damage_calculator`.
#[cfg(any(test, feature = "test-support"))]
pub fn explode_blocks_in_order(
    world: &Arc<World>,
    source: Option<SharedEntity>,
    damage_calculator: Option<&dyn ExplosionDamageCalculator>,
    immutable_calculator: Option<&dyn ImmutableExplosionBlockCalculator>,
    center: DVec3,
    radius: f32,
    random: &mut LegacyRandom,
) -> ExplosionBlockOrder {
    let explosion = ServerExplosion::new(
        world,
        source,
        None,
        damage_calculator,
        immutable_calculator,
        center,
        radius,
        false,
        BlockInteraction::DestroyWithDecay,
    );
    let immutable_region_complete = immutable_calculator.map(|_| {
        explosion
            .immutable_ray_region_bounds(0)
            .and_then(|bounds| {
                world.try_with_block_region(bounds, |region| region.has_complete_data())
            })
            .unwrap_or(false)
    });
    let mut affected = explosion.calculate_exploded_positions(|| random.next_f32());
    let iteration = affected.clone();
    explosion.interact_with_blocks(&mut affected, random);
    ExplosionBlockOrder {
        iteration,
        callbacks: affected,
        immutable_region_complete,
    }
}

#[cfg(test)]
mod tests;
