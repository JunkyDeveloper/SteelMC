//! Menu slots used by block content menus.

mod anvil_slots;
mod enchantment_slots;
mod furnace_slots;

pub use anvil_slots::*;
pub use enchantment_slots::EnchantItemSlot;
pub use furnace_slots::{FurnaceFuelSlot, FurnaceResultSlot};
