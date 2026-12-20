//! Vanilla redstone signal queries shared by live and test level readers.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::BlockStateProperties;
use steel_registry::vanilla_blocks;
use steel_utils::{BlockPos, BlockStateId, Direction};

use super::LevelReader;
use crate::behavior::BLOCK_BEHAVIORS;

/// Maximum vanilla redstone signal strength.
pub const MAX_REDSTONE_SIGNAL: i32 = 15;

/// Minimum vanilla redstone signal strength.
pub const MIN_REDSTONE_SIGNAL: i32 = 0;

/// State carried through one synchronous redstone signal query.
///
/// Vanilla's default wire evaluator temporarily disables the singleton wire block's
/// signal output while it measures non-wire input. Steel carries that exclusion in
/// the query instead, avoiding mutable global behavior shared across worlds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SignalQueryContext {
    wire_signals_enabled: bool,
}

impl SignalQueryContext {
    pub const DEFAULT: Self = Self {
        wire_signals_enabled: true,
    };

    /// Returns whether redstone wire may emit signal during this query.
    #[must_use]
    pub const fn wire_signals_enabled(self) -> bool {
        self.wire_signals_enabled
    }

    /// Returns a query context that excludes redstone-wire output.
    ///
    /// Vanilla temporarily clears `RedStoneWireBlock.shouldSignal` while its
    /// default evaluator measures power supplied by non-wire neighbors.
    pub const fn without_wire_signals() -> Self {
        Self {
            wire_signals_enabled: false,
        }
    }
}

/// Read-only redstone signal queries matching vanilla `SignalGetter`.
pub trait SignalGetter: LevelReader {
    /// Returns whether `state` conducts direct power at this level position.
    fn is_redstone_conductor(&self, state: BlockStateId, pos: BlockPos) -> bool;

    /// Returns the direct signal emitted by the block at `pos` toward `direction`.
    fn get_direct_signal(&self, pos: BlockPos, direction: Direction) -> i32;

    /// Returns the strongest direct signal entering `pos` from its six neighbors.
    fn get_direct_signal_to(&self, pos: BlockPos) -> i32;

    /// Returns the side input used by vanilla diode blocks.
    fn get_control_input_signal(
        &self,
        pos: BlockPos,
        direction: Direction,
        only_diodes: bool,
    ) -> i32;

    /// Returns whether the block at `pos` supplies a signal toward `direction`.
    fn has_signal(&self, pos: BlockPos, direction: Direction) -> bool;

    /// Returns the signal supplied by the block at `pos` toward `direction`.
    fn get_signal(&self, pos: BlockPos, direction: Direction) -> i32;

    /// Returns the strongest signal at `pos`, including the block's own source value.
    fn get_best_own_or_neighbour_signal(&self, pos: BlockPos) -> i32;

    /// Returns whether any of the six neighbors supplies signal to `pos`.
    fn has_neighbor_signal(&self, pos: BlockPos) -> bool;

    /// Returns the strongest signal supplied to `pos` by its six neighbors.
    fn get_best_neighbor_signal(&self, pos: BlockPos) -> i32;
}

impl<T: LevelReader> SignalGetter for T {
    fn is_redstone_conductor(&self, state: BlockStateId, pos: BlockPos) -> bool {
        is_redstone_conductor(self, state, pos)
    }

    fn get_direct_signal(&self, pos: BlockPos, direction: Direction) -> i32 {
        get_direct_signal(self, pos, direction, SignalQueryContext::DEFAULT)
    }

    fn get_direct_signal_to(&self, pos: BlockPos) -> i32 {
        get_direct_signal_to(self, pos, SignalQueryContext::DEFAULT)
    }

    fn get_control_input_signal(
        &self,
        pos: BlockPos,
        direction: Direction,
        only_diodes: bool,
    ) -> i32 {
        get_control_input_signal(self, pos, direction, only_diodes)
    }

    fn has_signal(&self, pos: BlockPos, direction: Direction) -> bool {
        get_signal(self, pos, direction, SignalQueryContext::DEFAULT) > MIN_REDSTONE_SIGNAL
    }

    fn get_signal(&self, pos: BlockPos, direction: Direction) -> i32 {
        get_signal(self, pos, direction, SignalQueryContext::DEFAULT)
    }

    fn get_best_own_or_neighbour_signal(&self, pos: BlockPos) -> i32 {
        get_best_own_or_neighbour_signal(self, pos, SignalQueryContext::DEFAULT)
    }

    fn has_neighbor_signal(&self, pos: BlockPos) -> bool {
        has_neighbor_signal(self, pos, SignalQueryContext::DEFAULT)
    }

    fn get_best_neighbor_signal(&self, pos: BlockPos) -> i32 {
        get_best_neighbor_signal(self, pos, SignalQueryContext::DEFAULT)
    }
}

pub fn is_redstone_conductor(
    level: &dyn LevelReader,
    state: BlockStateId,
    pos: BlockPos,
) -> bool {
    BLOCK_BEHAVIORS
        .get_behavior(state.get_block())
        .is_redstone_conductor(state, level, pos)
}

pub(crate) fn get_direct_signal(
    level: &dyn LevelReader,
    pos: BlockPos,
    direction: Direction,
    context: SignalQueryContext,
) -> i32 {
    let state = level.get_block_state(pos);
    BLOCK_BEHAVIORS
        .get_behavior(state.get_block())
        .get_direct_signal(state, level, pos, direction, context)
}

pub(crate) fn get_direct_signal_to(
    level: &dyn LevelReader,
    pos: BlockPos,
    context: SignalQueryContext,
) -> i32 {
    let mut result = MIN_REDSTONE_SIGNAL;
    for direction in Direction::ALL {
        result = result.max(get_direct_signal(
            level,
            direction.relative(pos),
            direction,
            context,
        ));
        if result >= MAX_REDSTONE_SIGNAL {
            return result;
        }
    }
    result
}

pub fn get_control_input_signal(
    level: &dyn LevelReader,
    pos: BlockPos,
    direction: Direction,
    only_diodes: bool,
) -> i32 {
    let state = level.get_block_state(pos);
    let behavior = BLOCK_BEHAVIORS.get_behavior(state.get_block());
    if only_diodes {
        return if behavior.is_diode() {
            get_direct_signal(level, pos, direction, SignalQueryContext::DEFAULT)
        } else {
            MIN_REDSTONE_SIGNAL
        };
    }
    if state.get_block() == &vanilla_blocks::REDSTONE_BLOCK {
        return MAX_REDSTONE_SIGNAL;
    }
    if state.get_block() == &vanilla_blocks::REDSTONE_WIRE {
        return i32::from(state.get_value(&BlockStateProperties::POWER));
    }
    if behavior.is_signal_source(state, SignalQueryContext::DEFAULT) {
        get_direct_signal(level, pos, direction, SignalQueryContext::DEFAULT)
    } else {
        MIN_REDSTONE_SIGNAL
    }
}

pub fn get_signal(
    level: &dyn LevelReader,
    pos: BlockPos,
    direction: Direction,
    context: SignalQueryContext,
) -> i32 {
    let state = level.get_block_state(pos);
    let behavior = BLOCK_BEHAVIORS.get_behavior(state.get_block());
    let signal = behavior.get_signal(state, level, pos, direction, context);
    if behavior.is_redstone_conductor(state, level, pos) {
        signal.max(get_direct_signal_to(level, pos, context))
    } else {
        signal
    }
}

pub(crate) fn get_best_own_or_neighbour_signal(
    level: &dyn LevelReader,
    pos: BlockPos,
    context: SignalQueryContext,
) -> i32 {
    let state = level.get_block_state(pos);
    let behavior = BLOCK_BEHAVIORS.get_behavior(state.get_block());
    let own_signal = if behavior.is_signal_source(state, context) {
        behavior.get_own_signal(state, level, pos, context)
    } else {
        MIN_REDSTONE_SIGNAL
    };
    get_best_neighbor_signal(level, pos, context).max(own_signal)
}

pub(crate) fn has_neighbor_signal(
    level: &dyn LevelReader,
    pos: BlockPos,
    context: SignalQueryContext,
) -> bool {
    Direction::ALL.into_iter().any(|direction| {
        get_signal(level, direction.relative(pos), direction, context) > MIN_REDSTONE_SIGNAL
    })
}

/// Returns the strongest signal any neighbor emits into `pos`.
pub fn get_best_neighbor_signal(
    level: &dyn LevelReader,
    pos: BlockPos,
    context: SignalQueryContext,
) -> i32 {
    let mut best = MIN_REDSTONE_SIGNAL;
    for direction in Direction::ALL {
        let signal = get_signal(level, direction.relative(pos), direction, context);
        if signal >= MAX_REDSTONE_SIGNAL {
            return MAX_REDSTONE_SIGNAL;
        }
        best = best.max(signal);
    }
    best
}
