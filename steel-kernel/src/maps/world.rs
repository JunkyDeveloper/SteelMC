use std::sync::Arc;

use steel_registry::data_components::vanilla_components::MAP_ID;
use steel_registry::data_components::vanilla_components::MapId;
use steel_registry::item_stack::ItemStack;
use steel_registry::vanilla_items;
use steel_utils::locks::SyncMutex;

use super::MapItemSavedData;
use crate::world::World;
use crate::{inventory::container::Container, player::Player};

impl World {
    /// Resolves a map through the shared map namespace of this world's domain.
    pub fn get_map_data(&self, id: MapId) -> Option<Arc<SyncMutex<MapItemSavedData>>> {
        self.maps.read().get(id)
    }

    /// Allocates a domain map ID and installs its initial saved data together.
    pub fn add_map_data(&self, data: MapItemSavedData) -> MapId {
        self.maps.read().insert(data)
    }
}

/// Stack-level map helpers; vanilla keeps these as `MapItem` statics.
impl MapItemSavedData {
    /// Creates a filled map whose fresh saved data is centered on the scale grid.
    #[must_use]
    pub fn create_filled_map(
        world: &World,
        origin_x: i32,
        origin_z: i32,
        scale: i8,
        tracking_position: bool,
        unlimited_tracking: bool,
    ) -> ItemStack {
        let mut stack = ItemStack::new(&vanilla_items::FILLED_MAP);
        Self::apply_new_saved_data(
            world,
            &mut stack,
            origin_x,
            origin_z,
            scale,
            tracking_position,
            unlimited_tracking,
        );
        stack
    }

    /// Adds fresh saved map data to `stack` without changing its item type.
    pub fn apply_new_saved_data(
        world: &World,
        stack: &mut ItemStack,
        origin_x: i32,
        origin_z: i32,
        scale: i8,
        tracking_position: bool,
        unlimited_tracking: bool,
    ) {
        let data = Self::create_fresh(
            f64::from(origin_x),
            f64::from(origin_z),
            scale,
            tracking_position,
            unlimited_tracking,
            world.key.clone(),
        );
        stack.set(MAP_ID, world.add_map_data(data));
    }

    /// Resolves the saved data of `stack`'s map in the world's domain.
    #[must_use]
    pub fn get_saved_data(world: &World, stack: &ItemStack) -> Option<Arc<SyncMutex<Self>>> {
        world.get_map_data(*stack.get(MAP_ID)?)
    }
}

impl Player {
    pub(crate) fn synchronize_special_item_updates(&self) {
        let ids = self
            .inventory
            .lock()
            .items()
            .iter()
            .filter(|stack| !stack.is_empty())
            .filter_map(|stack| stack.get(MAP_ID).copied())
            .collect::<Vec<_>>();
        let world = self.get_world();
        for id in ids {
            let Some(data) = world.get_map_data(id) else {
                continue;
            };
            let packet = data.lock().update_packet(id, self);
            if let Some(packet) = packet {
                self.send_packet(packet);
            }
        }
    }
}
