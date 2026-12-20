//! # Steel Blocks
//!
//! Vanilla block, item and block entity behaviors, registered into the kernel registries
//! through [`steel_kernel::behavior::BLOCK_BEHAVIOR_REGISTRARS`],
//! [`steel_kernel::behavior::ITEM_BEHAVIOR_REGISTRARS`] and
//! [`steel_kernel::block_entity::BLOCK_ENTITY_REGISTRARS`].

pub mod block_entities;
pub mod blocks;
pub mod items;
mod menus;
mod slots;

#[expect(warnings)]
#[rustfmt::skip]
#[path = "generated/blocks.rs"]
pub mod block_behaviors;

#[expect(warnings)]
#[rustfmt::skip]
#[path = "generated/candle_cakes.rs"]
pub mod candle_cakes;

#[allow(warnings)]
#[rustfmt::skip]
#[path = "generated/items.rs"]
pub mod item_behaviors;

#[expect(warnings)]
#[rustfmt::skip]
#[path = "generated/waxables.rs"]
pub mod waxables;

#[expect(warnings)]
#[rustfmt::skip]
#[path = "generated/weathering.rs"]
pub mod weathering;

#[expect(warnings)]
#[rustfmt::skip]
#[path = "generated/skull_types.rs"]
pub mod skull_types;

use linkme::distributed_slice;

use steel_kernel::behavior::{BLOCK_BEHAVIOR_REGISTRARS, ITEM_BEHAVIOR_REGISTRARS};
use steel_kernel::block_entity::{BLOCK_ENTITY_REGISTRARS, BlockEntityRegistry};
use steel_macros::register_block_entities;

#[distributed_slice(BLOCK_BEHAVIOR_REGISTRARS)]
static REGISTER_BLOCK_BEHAVIORS: fn(&mut steel_kernel::behavior::BlockBehaviorRegistry) =
    block_behaviors::register_block_behaviors;

#[distributed_slice(ITEM_BEHAVIOR_REGISTRARS)]
static REGISTER_ITEM_BEHAVIORS: fn(&mut steel_kernel::behavior::ItemBehaviorRegistry) =
    item_behaviors::register_item_behaviors;

#[distributed_slice(BLOCK_ENTITY_REGISTRARS)]
fn register_block_entities(registry: &mut BlockEntityRegistry) {
    use block_entities::*;

    register_block_entities!(
        registry,
        SIGN => SignBlockEntity::new,
        HANGING_SIGN => SignBlockEntity::new_hanging,
        CHEST => ChestBlockEntity::new,
        BARREL => BarrelBlockEntity::new,
        BEACON => BeaconBlockEntity::new,
        CONDUIT => ConduitBlockEntity::new,
        FURNACE => FurnaceBlockEntity::new,
        BLAST_FURNACE => BlastFurnaceBlockEntity::new,
        SMOKER => SmokerBlockEntity::new,
        CAMPFIRE => CampfireBlockEntity::new,
        CHISELED_BOOKSHELF => ChiseledBookShelfBlockEntity::new,
        JUKEBOX => JukeboxBlockEntity::new,
        DECORATED_POT => DecoratedPotBlockEntity::new,
        BEEHIVE => BeehiveBlockEntity::new,
        BELL => BellBlockEntity::new,
        COMPARATOR => ComparatorBlockEntity::new,
        DAYLIGHT_DETECTOR => DaylightDetectorBlockEntity::new,
        PISTON => PistonMovingBlockEntity::new,
        BRUSHABLE_BLOCK => BrushableBlockEntity::new,
        END_GATEWAY => EndGatewayBlockEntity::new,
        END_PORTAL => EndPortalBlockEntity::new,
        ENDER_CHEST => EnderChestBlockEntity::new,
        BANNER => BannerBlockEntity::from_state,
        ENCHANTING_TABLE => EnchantingTableBlockEntity::new,
        POTENT_SULFUR => PotentSulfurBlockEntity::new,
        SHULKER_BOX => ShulkerBoxBlockEntity::new,
        MOB_SPAWNER => SpawnerBlockEntity::new,
        SKULL => SkullBlockEntity::new,
    );
}
