//! Shared living-entity fixture.

use std::sync::{Arc, Weak};

use glam::DVec3;

use steel_registry::entity_type::EntityTypeRef;
use steel_registry::equipment::EquipmentSlot;
use steel_registry::item_stack::ItemStack;
use steel_registry::items::ItemRef;
use steel_registry::vanilla_entity_data::LivingEntityData;
use steel_registry::vanilla_mob_effects;
use steel_utils::Identifier;
use steel_utils::locks::SyncMutex;

use super::{synced_with_health, test_world};
use crate::entity::MobEffectInstance;
use crate::entity::component::{Component, Has};
use crate::entity::prelude::*;
use crate::entity::{
    EntityBase, EntityProps, EntitySyncedData, EntityTable, LivingEntityBase, LivingProps,
    LivingTable, WeakSelf, living_entity,
};
use crate::world::World;

/// Minimal living entity for tests that need equipment and living callbacks.
pub struct TestLivingEntity {
    base: EntityBase,
    living_base: LivingEntityBase,
    entity_data: SyncMutex<LivingEntityData>,
    broken_slots: SyncMutex<Vec<EquipmentSlot>>,
    damage_types: SyncMutex<Vec<Identifier>>,
    entity_type: EntityTypeRef,
    rejects_wither: bool,
}

impl TestLivingEntity {
    /// Creates an entity in [`test_world`] with full health.
    #[must_use]
    pub fn new(id: i32, entity_type: EntityTypeRef) -> Self {
        Self::new_in_world(id, entity_type, test_world())
    }

    /// Creates an entity in `world` with full health.
    #[must_use]
    pub fn new_in_world(id: i32, entity_type: EntityTypeRef, world: &Arc<World>) -> Self {
        Self::with_world(id, entity_type, Arc::downgrade(world))
    }

    fn with_world(id: i32, entity_type: EntityTypeRef, world: Weak<World>) -> Self {
        Self {
            base: EntityBase::new(
                id,
                DVec3::ZERO,
                entity_type.dimensions,
                world,
                WeakSelf::detached(),
            ),
            living_base: LivingEntityBase::without_synced_data(entity_type),
            entity_data: SyncMutex::new(synced_with_health(LivingEntityData::new(), 20.0)),
            broken_slots: SyncMutex::new(Vec::new()),
            damage_types: SyncMutex::new(Vec::new()),
            entity_type,
            rejects_wither: false,
        }
    }

    /// Makes the entity immune to the Wither effect, like a wither skeleton.
    #[must_use]
    pub const fn rejecting_wither(mut self) -> Self {
        self.rejects_wither = true;
        self
    }

    /// Returns the damage types of every hit the entity took, in order.
    pub fn damage_type_keys(&self) -> Vec<Identifier> {
        self.damage_types.lock().clone()
    }

    /// Puts `stack` into `slot`.
    pub fn equip(&self, slot: EquipmentSlot, stack: ItemStack) {
        self.living_base.equipment().lock().set(slot, stack);
    }

    /// Returns the slots whose items broke, in order.
    pub fn broken_slots(&self) -> Vec<EquipmentSlot> {
        self.broken_slots.lock().clone()
    }
}

crate::entity::impl_test_downcast_type!(TestLivingEntity);

impl EntityTable for TestLivingEntity {
    type Layer = LivingLayer;
    const ENTITY: EntityProps<Self> = EntityProps {
        with_weapon_item: Self::entity_with_weapon_item,
        // Records each hit before the living layer takes it.
        hurt: |entity, world, source, amount| {
            entity
                .damage_types
                .lock()
                .push(source.damage_type.key.clone());
            living_entity::hurt(entity, world, source, amount)
        },
        ..living_entity::entity_props()
    };
}

impl TestLivingEntity {
    fn entity_with_weapon_item(&self, visitor: &mut dyn FnMut(Option<&ItemStack>)) {
        let equipment =
            self.living_base.equipment().try_lock().expect(
                "entity effects must release equipment locks before inspecting source weapons",
            );
        visitor(Some(equipment.get_ref(EquipmentSlot::MainHand)));
    }
}

impl Entity for TestLivingEntity {
    fn synced_data(&self) -> Option<&dyn EntitySyncedData> {
        Some(&self.entity_data)
    }

    fn for_each_component<'a>(&'a self, visit: &mut dyn FnMut(&'a dyn Component)) {
        visit(&self.living_base);
    }

    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn entity_type(&self) -> EntityTypeRef {
        self.entity_type
    }
}

impl TestLivingEntity {
    #[expect(
        clippy::unused_self,
        reason = "kept as a method of the view for callers; the body does not need the entity"
    )]
    const fn living_get_absorption_amount(&self) -> f32 {
        0.0
    }

    #[expect(
        clippy::unused_self,
        reason = "kept as a method of the view for callers; the body does not need the entity"
    )]
    const fn living_set_absorption_amount(&self, _amount: f32) {}

    fn living_on_equipped_item_broken(&self, _item: ItemRef, slot: EquipmentSlot) {
        self.broken_slots.lock().push(slot);
    }

    fn living_can_be_affected(&self, effect: &MobEffectInstance) -> bool {
        if self.rejects_wither && effect.effect() == vanilla_mob_effects::WITHER {
            return false;
        }
        living_entity::can_be_affected(self, effect)
    }
}

impl LivingTable for TestLivingEntity {
    const LIVING: LivingProps<Self> = LivingProps {
        absorption_amount: Self::living_get_absorption_amount,
        set_absorption_amount: Self::living_set_absorption_amount,
        on_equipped_item_broken: Self::living_on_equipped_item_broken,
        can_be_affected: Self::living_can_be_affected,
        ..LivingProps::new()
    };
}

impl Has<LivingEntityBase> for TestLivingEntity {
    fn component(&self) -> &LivingEntityBase {
        &self.living_base
    }
}
