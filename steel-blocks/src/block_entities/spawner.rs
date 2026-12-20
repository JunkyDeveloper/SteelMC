//! Normal mob-spawner block entity.

use std::sync::{Arc, Weak};

use simdnbt::borrow::BaseNbtCompound as BorrowedNbtCompound;
use simdnbt::owned::NbtCompound;

use steel_kernel::block_entity::spawner::{
    BaseSpawner, BaseSpawnerConfig, EVENT_SPAWN, SpawnData, Spawner, WeightedSpawnData,
};
use steel_kernel::block_entity::{BlockEntity, BlockEntityBase};
use steel_kernel::world::World;
use steel_registry::data_components::components::EntityData;
use steel_registry::entity_type::EntityTypeRef;
use steel_registry::{vanilla_block_entity_types, vanilla_blocks};
use steel_utils::{BlockPos, BlockStateId, DowncastType, DowncastTypeKey};

/// Concrete normal mob-spawner block entity.
pub struct SpawnerBlockEntity {
    base: BlockEntityBase,
    spawner: BaseSpawner,
}

// SAFETY: This key is owned by Steel and uniquely identifies `SpawnerBlockEntity`.
unsafe impl DowncastType for SpawnerBlockEntity {
    const TYPE_KEY: DowncastTypeKey = DowncastTypeKey::new("steel:block_entity/spawner");
}

impl SpawnerBlockEntity {
    /// Creates a normal mob-spawner block entity.
    #[must_use]
    pub fn new(level: Weak<World>, pos: BlockPos, state: BlockStateId) -> Self {
        Self {
            base: BlockEntityBase::new(&vanilla_block_entity_types::MOB_SPAWNER, level, pos, state),
            spawner: BaseSpawner::new(),
        }
    }

    fn save_and_sync(&self) {
        self.set_changed();
        if let Some(world) = self.get_level() {
            world.send_block_updated(self.get_block_pos());
        }
    }
}

impl Spawner for SpawnerBlockEntity {
    fn set_entity_id(&self, entity_type: EntityTypeRef) {
        self.spawner.set_entity_id(entity_type);
        self.save_and_sync();
    }

    fn set_entity_data(&self, entity_data: &EntityData) {
        self.spawner.set_entity_data(entity_data);
        self.save_and_sync();
    }

    fn spawn_delay(&self) -> i32 {
        self.spawner.spawn_delay()
    }

    fn set_spawn_delay(&self, delay: i32) {
        self.spawner.set_spawn_delay(delay);
        self.save_and_sync();
    }

    fn config(&self) -> BaseSpawnerConfig {
        self.spawner.config()
    }

    fn set_config(&self, config: BaseSpawnerConfig) {
        self.spawner.set_config(config);
        self.save_and_sync();
    }

    fn spawn_potentials(&self) -> Vec<WeightedSpawnData> {
        self.spawner.spawn_potentials()
    }

    fn set_spawn_potentials(&self, potentials: Vec<WeightedSpawnData>) {
        self.spawner.set_spawn_potentials(potentials);
        self.save_and_sync();
    }

    fn next_spawn_data(&self) -> Option<SpawnData> {
        self.spawner.next_spawn_data()
    }

    fn set_next_spawn_data(&self, data: SpawnData) {
        self.spawner.set_next_spawn_data(data);
        self.save_and_sync();
    }
}

impl BlockEntity for SpawnerBlockEntity {
    fn base(&self) -> &BlockEntityBase {
        &self.base
    }

    fn load_additional(&self, nbt: &BorrowedNbtCompound<'_>) {
        self.spawner.load(&nbt.into());
    }

    fn save_additional(&self, nbt: &mut NbtCompound) {
        self.spawner.save(nbt);
    }

    fn get_update_tag(&self) -> Option<NbtCompound> {
        let mut nbt = self.save_custom_only();
        nbt.remove("SpawnPotentials");
        Some(nbt)
    }

    fn trigger_event(&self, event: i32, _data: i32) -> bool {
        self.spawner.on_event_triggered(event)
    }

    fn as_spawner(&self) -> Option<&dyn Spawner> {
        Some(self)
    }

    fn tick(&self, world: &Arc<World>) {
        let pos = self.get_block_pos();
        let result = self.spawner.server_tick(world, pos, || {
            world.block_event(pos, &vanilla_blocks::SPAWNER, EVENT_SPAWN, 0);
        });
        if result.state_changed {
            self.set_changed();
        }
        if result.next_spawn_data_changed {
            world.send_block_updated(pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;
    use std::sync::Weak;

    use simdnbt::borrow::read_compound;
    use simdnbt::owned::{NbtCompound, NbtList};

    use steel_kernel::block_entity::BlockEntity as _;
    use steel_kernel::block_entity::spawner::SpawnData;
    use steel_registry::blocks::block_state_ext::BlockStateExt as _;
    use steel_registry::{init_vanilla_registry, vanilla_blocks};
    use steel_utils::BlockPos;

    use super::SpawnerBlockEntity;

    fn zombie_spawn_data() -> SpawnData {
        let mut entity = NbtCompound::new();
        entity.insert("id", "minecraft:zombie");
        SpawnData {
            entity_to_spawn: entity,
            custom_spawn_rules: None,
            equipment: None,
        }
    }

    #[test]
    fn update_tag_omits_spawn_potentials_for_client_sync() {
        init_vanilla_registry();
        let mut root = NbtCompound::new();
        root.insert("SpawnData", zombie_spawn_data().to_nbt());
        root.insert(
            "SpawnPotentials",
            NbtList::Compound(vec![NbtCompound::new()]),
        );
        let mut bytes = Vec::new();
        root.write(&mut bytes);
        let borrowed = read_compound(&mut Cursor::new(bytes.as_slice()))
            .expect("spawner NBT should be readable");

        let spawner = SpawnerBlockEntity::new(
            Weak::new(),
            BlockPos::ZERO,
            vanilla_blocks::SPAWNER.default_state(),
        );
        spawner.load_additional(&borrowed);
        let update_tag = spawner
            .get_update_tag()
            .expect("spawner should provide an update tag");

        assert!(update_tag.get("SpawnPotentials").is_none());
        assert!(update_tag.get("SpawnData").is_some());
    }
}
