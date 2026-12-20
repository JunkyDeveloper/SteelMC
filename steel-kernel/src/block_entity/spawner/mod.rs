//! Mob-spawner logic shared by spawner block entities and spawner minecarts.

mod base_spawner;
mod spawn_data;
#[cfg(test)]
mod tests;

use steel_registry::data_components::components::EntityData;
use steel_registry::entity_type::EntityTypeRef;

pub use base_spawner::{BaseSpawner, BaseSpawnerConfig, EVENT_SPAWN};
pub use spawn_data::{CustomSpawnRules, EquipmentTable, LightRange, SpawnData, WeightedSpawnData};

/// Capability implemented by normal spawner block entities.
pub trait Spawner {
    /// Sets the next spawn entity type.
    fn set_entity_id(&self, entity_type: EntityTypeRef);

    /// Sets the next spawn entity type and merges the rest of `entity_data` into it.
    fn set_entity_data(&self, entity_data: &EntityData);

    /// Returns the ticks left until the next spawn cycle.
    fn spawn_delay(&self) -> i32;

    /// Sets the ticks left until the next spawn cycle.
    fn set_spawn_delay(&self, delay: i32);

    /// Returns the spawn-cycle limits.
    fn config(&self) -> BaseSpawnerConfig;

    /// Replaces the spawn-cycle limits.
    fn set_config(&self, config: BaseSpawnerConfig);

    /// Returns the weighted entries the next spawn data is picked from.
    fn spawn_potentials(&self) -> Vec<WeightedSpawnData>;

    /// Replaces the weighted entries the next spawn data is picked from.
    fn set_spawn_potentials(&self, potentials: Vec<WeightedSpawnData>);

    /// Returns the active spawn data, if one has been selected.
    fn next_spawn_data(&self) -> Option<SpawnData>;

    /// Replaces the active spawn data.
    fn set_next_spawn_data(&self, data: SpawnData);
}
