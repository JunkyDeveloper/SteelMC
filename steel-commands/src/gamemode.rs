//! Player game-mode command and permission projection.

use std::slice;

use text_components::TextComponent;

use steel_utils::{Identifier, translations, types::GameType};

use steel_kernel::command::{
    brigadier::{CommandNodeBuilder, CommandSyntaxError},
    execution::{
        CommandSource, SteelArgumentType, SteelCommandContext, SteelCommandRuntime, argument,
        literal,
    },
    game_mode::{set_game_mode, source_can_change_game_mode, visible_permission},
    registration::CommandRegistration,
};

pub(super) fn registration() -> CommandRegistration<CommandSource> {
    CommandRegistration::new(Identifier::vanilla_static("gamemode"), |_| command())
        .permission(visible_permission())
}

fn command() -> CommandNodeBuilder<CommandSource, SteelCommandRuntime> {
    literal("gamemode").then(
        argument("gamemode", SteelArgumentType::game_mode())
            .executes(set_own_game_mode)
            .then(argument("target", SteelArgumentType::players()).executes(set_target_game_mode)),
    )
}

fn set_own_game_mode(
    context: &SteelCommandContext<CommandSource>,
) -> Result<i32, CommandSyntaxError> {
    let game_mode = required_game_mode(context)?;
    require_game_mode_permission(context.source(), game_mode)?;
    let Some(player) = context.source().player() else {
        return Err(CommandSyntaxError::dynamic(TextComponent::from(
            &translations::PERMISSIONS_REQUIRES_PLAYER,
        )));
    };
    set_game_mode(context.source(), slice::from_ref(player), game_mode)
}

fn set_target_game_mode(
    context: &SteelCommandContext<CommandSource>,
) -> Result<i32, CommandSyntaxError> {
    let game_mode = required_game_mode(context)?;
    require_game_mode_permission(context.source(), game_mode)?;
    let targets = context.players("target")?;
    set_game_mode(context.source(), &targets, game_mode)
}

fn required_game_mode(
    context: &SteelCommandContext<CommandSource>,
) -> Result<GameType, CommandSyntaxError> {
    context.game_mode("gamemode")
}

fn require_game_mode_permission(
    source: &CommandSource,
    game_mode: GameType,
) -> Result<(), CommandSyntaxError> {
    if source_can_change_game_mode(source, game_mode) {
        return Ok(());
    }
    Err(CommandSyntaxError::dynamic(format!(
        "You do not have permission to use game mode {}",
        game_mode.name()
    )))
}

#[cfg(test)]
mod tests {
    use steel_registry::init_vanilla_registry;

    use super::*;
    use crate::create_dispatcher;

    #[test]
    fn gamemode_graph_matches_vanilla_shape() {
        init_vanilla_registry();
        let Ok(dispatcher) = create_dispatcher() else {
            panic!("built-in commands should register");
        };
        let Some(root) = dispatcher.children(dispatcher.root()).and_then(|children| {
            children.iter().copied().find(|child| {
                dispatcher
                    .node(*child)
                    .is_some_and(|node| node.name() == "gamemode")
            })
        }) else {
            panic!("gamemode root should exist");
        };
        let Some(game_mode) = dispatcher
            .children(root)
            .and_then(|children| children.first())
            .copied()
        else {
            panic!("gamemode argument should exist");
        };
        assert!(matches!(
            dispatcher.node(game_mode),
            Some(node)
                if node.is_executable()
                    && node.argument_type() == Some(&SteelArgumentType::game_mode())
        ));
        let Some(target) = dispatcher
            .children(game_mode)
            .and_then(|children| children.first())
        else {
            panic!("target argument should exist");
        };
        assert!(matches!(
            dispatcher.node(*target),
            Some(node)
                if node.name() == "target"
                    && node.is_executable()
                    && node.argument_type() == Some(&SteelArgumentType::players())
        ));
    }
}
