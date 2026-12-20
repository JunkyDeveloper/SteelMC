//! Vanilla menu kind implementations.

pub mod anvil;
mod basic_menu;
mod block_chest_menu;
mod crafting_menu;
mod ender_chest_menu;
mod generic_9x_menu;
mod grindstone_menu;
mod inventory_menu;

pub use basic_menu::BasicKind;
pub use block_chest_menu::block_chest;
pub use crafting_menu::{CraftingKind, crafting};
pub use ender_chest_menu::{EnderChestKind, ender_chest};
pub use generic_9x_menu::{Generic9xKind, generic_9x_menu};
pub use grindstone_menu::{GrindstoneKind, grindstone};
pub use inventory_menu::{INVENTORY_MENU_CONTAINER_ID, InventoryKind, inventory_menu};
