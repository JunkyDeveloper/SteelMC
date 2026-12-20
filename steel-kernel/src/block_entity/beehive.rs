//! Beehive capability used by worldgen tree decorators.

/// Occupant storage of vanilla `BeehiveBlockEntity`.
pub trait Beehive {
    /// Stores a freshly generated bee, like vanilla `Occupant.create(ticksInHive)`.
    fn store_worldgen_bee(&self, ticks_in_hive: i32);
}
