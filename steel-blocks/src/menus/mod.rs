//! Menus opened by vanilla block content.

mod anvil_menu;
mod beacon_menu;
mod enchantment_menu;
mod furnace_menu;
mod shulker_box_menu;

pub use anvil_menu::{AnvilKind, anvil};
pub use beacon_menu::{BeaconKind, beacon};
pub use enchantment_menu::{EnchantmentKind, enchantment};
pub use furnace_menu::{FurnaceMenuKind, furnace_menu};
pub use shulker_box_menu::{ShulkerBoxKind, shulker_box};
