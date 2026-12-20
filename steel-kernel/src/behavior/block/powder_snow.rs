//! Vanilla `PowderSnowBlock` statics shared with entity movement.

use steel_registry::vanilla_entity_type_tags::EntityTypeTag;
use steel_registry::{REGISTRY, TaggedRegistryExt as _, vanilla_items};

use crate::entity::prelude::*;
use crate::entity::{Entity, Living};
use crate::inventory::equipment::EquipmentSlot;

pub fn can_entity_walk_on_powder_snow<E: Entity + ?Sized>(entity: &E) -> bool {
    if REGISTRY.entity_types.is_in_tag(
        entity.entity_type(),
        EntityTypeTag::POWDER_SNOW_WALKABLE_MOBS,
    ) {
        return true;
    }

    let Some(living) = entity.cast::<Living<'_>>() else {
        return false;
    };
    let mut has_leather_boots = false;
    living.with_equipment_slot(EquipmentSlot::Feet, &mut |item_stack| {
        has_leather_boots = item_stack.is(&vanilla_items::LEATHER_BOOTS);
    });
    has_leather_boots
}
