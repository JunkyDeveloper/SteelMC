//! Random sequence tests that need the vanilla barrel.

use std::sync::Arc;

use tokio::runtime::Builder;

use steel_utils::Identifier;
use steel_utils::random::Random as _;

use steel_core::loot::random_sequences::RandomSequences;
use steel_core::loot::vanilla_loot_tables;
use steel_core::test_support::internals::{load_domain_random_sequences, world_random_sequences};
use steel_core::world::World;

fn draw(sequences: &RandomSequences, key: &Identifier) -> i64 {
    sequences
        .with_random(key, |random| Ok(random.next_i64()))
        .expect("sequence draw")
}

fn bound(world: &World) -> Arc<RandomSequences> {
    world_random_sequences(world).expect("bound")
}

#[test]
fn zero_seed_barrels_share_the_named_stream_for_generation_and_placement() {
    use steel_registry::{
        data_components::vanilla_components::SeededContainerLoot, vanilla_blocks,
    };
    use steel_utils::BlockPos;

    use steel_core::{
        block_entity::{BlockEntity as _, RandomizableContainer as _, entities::BarrelBlockEntity},
        inventory::{
            container::{Container as _, SimpleContainer},
            lock::ContainerLockGuard,
        },
        loot::LootContext,
        test_support::test_domain,
    };

    let worlds = test_domain("barrel_sequences", &["overworld", "nether"]);
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    runtime.block_on(async {
        let _domains = load_domain_random_sequences(&worlds)
            .await
            .expect("bind streams");
        let primary = worlds.default_world("barrel_sequences").expect("primary");
        let expected = RandomSequences::new_for_test(primary.level_data.read().seed());
        let table = &vanilla_loot_tables::CHESTS_SPAWN_BONUS_CHEST;
        let sequence = table.random_sequence.as_ref().expect("named sequence");
        for world in [
            primary,
            worlds
                .get(&Identifier::new_static("barrel_sequences", "nether"))
                .expect("nether"),
        ] {
            let barrel = BarrelBlockEntity::new(
                Arc::downgrade(world),
                BlockPos::new(1, 64, 1),
                vanilla_blocks::BARREL.default_state(),
            );
            barrel.set_loot_table(Some(SeededContainerLoot::new(table.key.clone(), 0)));
            let mut expected_items = SimpleContainer::new(27);
            expected
                .with_random(sequence, |random| {
                    let mut context = LootContext::new(random);
                    table
                        .generate_for_container(&mut context)?
                        .fill(&mut expected_items);
                    Ok(())
                })
                .expect("expected fill");
            let storage = barrel.container_ref().expect("container");
            let guard = ContainerLockGuard::lock_all(&[&storage]).expect("lazy zero-seed fill");
            assert_eq!(
                guard
                    .get(storage.container_id())
                    .expect("locked storage")
                    .items(),
                expected_items.items()
            );
            drop(guard);
        }
        let actual = bound(primary);
        assert_eq!(draw(&actual, sequence), draw(&expected, sequence));
    });
}
