//! Tick-owned Minecraft command execution.

mod argument;
mod biome;
mod block;
mod compound_tag;
mod coordinates;
mod duration;
mod item;
mod item_predicate;
mod message;
mod nbt;
mod permission;
mod poi;
mod profile;
mod queue;
mod runtime;
mod score;
mod selector;
mod source;
mod structure;
mod suggestions;
mod swing_animation;
mod text;
mod world;

pub use argument::SteelArgumentType;
pub(crate) use argument::{SteelArgumentParser, SteelArgumentSuggestionContext};
pub use biome::BiomeOrTag;
pub use block::{BlockInput, BlockPredicate, placement_flags};
pub use coordinates::Coordinates;
pub(crate) use item_predicate::ItemPredicate;
pub(crate) use permission::{PermissionCollectionName, PermissionGroupName};
pub use poi::PoiOrTag;
pub use profile::GameProfileArgument;
pub use queue::CommandSuspensionOrder;
pub use queue::{
    ChainModifiers, CommandResultSuspension, CommandResultSuspensionPoll, ExecutionControl,
};
pub(crate) use queue::{CommandExecutionContext, ExecutionStop};
#[cfg_attr(
    not(test),
    expect(
        unused_imports,
        reason = "custom scheduler extension hooks are retained for keyed command runtimes"
    )
)]
pub(crate) use queue::{CommandSuspension, CommandSuspensionPoll, EntryAction, Frame};
pub use runtime::{CustomCommandExecutor, CustomModifierExecutor};
pub use runtime::{
    SteelCommandContext, SteelCommandRuntime, SteelContextChain, SteelSuggestionContext, argument,
    literal,
};
pub(crate) use runtime::{SteelExecutor, SteelModifier};
pub use score::ScoreHolderWildcard;
pub(crate) use score::{IntRange, ScoreHolderArgument};
#[cfg(test)]
pub(crate) use selector::parse_entity_selector_text;
pub use source::{
    CommandArgumentSource, CommandPermissionSource, CommandResultCallback, CommandSource,
    ExecutionCommandSource,
};
pub use structure::StructureOrTagKey;
pub use suggestions::{FixedSuggestionProvider, suggest_list};
pub use text::CommandTextResolver;
pub(crate) use world::WorldArgument;

#[cfg(test)]
mod argument_tests;
#[cfg(test)]
mod tests;
