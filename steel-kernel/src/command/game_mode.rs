//! Game-mode change rules shared by `/gamemode` and the client game-mode switcher.

use std::{slice, sync::Arc};

use text_components::{TextComponent, translation::Translation};

use steel_registry::vanilla_game_rules::SEND_COMMAND_FEEDBACK;
use steel_utils::{Identifier, translations, types::GameType};

use crate::command::{
    brigadier::CommandSyntaxError,
    execution::{CommandPermissionSource, CommandSource},
    sender::CommandSender,
};
use crate::entity::{Entity, EntityMethods};
use crate::permission::{PermissionContext, PermissionExpr};
use crate::player::Player;
use crate::server::Server;
use crate::world::World;

const GAME_MODES: [GameType; 4] = [
    GameType::Survival,
    GameType::Creative,
    GameType::Adventure,
    GameType::Spectator,
];

/// Applies `game_mode` to each target, sending vanilla `/gamemode` feedback; returns how many changed.
pub fn set_game_mode(
    source: &CommandSource,
    targets: &[Arc<Player>],
    game_mode: GameType,
) -> Result<i32, CommandSyntaxError> {
    let mut changed = 0usize;
    let send_target_feedback = source.world().get_game_rule(&SEND_COMMAND_FEEDBACK);

    for target in targets {
        if !target.set_game_mode(game_mode) {
            continue;
        }
        changed += 1;

        if source
            .entity()
            .is_some_and(|entity| entity.uuid() == target.uuid())
        {
            let message = translations::COMMANDS_GAMEMODE_SUCCESS_SELF
                .message([TextComponent::from(game_mode_translation(game_mode))])
                .component();
            source.send_success(&message, true);
            continue;
        }

        if send_target_feedback {
            let message = translations::GAME_MODE_CHANGED
                .message([TextComponent::from(game_mode_translation(game_mode))])
                .component();
            target.send_message(&message);
        }
        let message = translations::COMMANDS_GAMEMODE_SUCCESS_OTHER
            .message([
                TextComponent::plain(target.plain_text_name()),
                TextComponent::from(game_mode_translation(game_mode)),
            ])
            .component();
        source.send_success(&message, true);
    }

    i32::try_from(changed).map_err(|_| {
        CommandSyntaxError::dynamic("Changed player count exceeds the command result range")
    })
}

/// Handles a client game-mode switcher request, authorized like `/gamemode` for the player itself.
pub fn handle_client_request(player: &Arc<Player>, server: &Arc<Server>, game_mode: GameType) {
    let world = player.get_world();
    if !player_can_change_game_mode(player, &world, game_mode) {
        log::warn!(
            "Player {} tried to change game mode to {} without permission",
            player.gameprofile.name(),
            game_mode.name()
        );
        return;
    }

    let source = CommandSource::new(
        CommandSender::Player(Arc::clone(player)),
        Arc::clone(server),
    );
    if let Err(error) = set_game_mode(&source, slice::from_ref(player), game_mode) {
        log::error!(
            "Failed to apply client game-mode change for {}: {error}",
            player.gameprofile.name()
        );
    }
}

/// Whether the player may use the client game-mode switcher for any game mode.
pub fn player_can_use_client_switcher(player: &Player, world: &World) -> bool {
    any_game_mode_allowed(|game_mode| player_can_change_game_mode(player, world, game_mode))
}

fn any_game_mode_allowed(mut allows_game_mode: impl FnMut(GameType) -> bool) -> bool {
    GAME_MODES.into_iter().any(&mut allows_game_mode)
}

/// Whether `source` may switch targets to `game_mode`.
#[must_use]
pub fn source_can_change_game_mode(source: &CommandSource, game_mode: GameType) -> bool {
    source.has_permission(&game_mode_permission(game_mode))
}

fn player_can_change_game_mode(player: &Player, world: &World, game_mode: GameType) -> bool {
    let context = PermissionContext::for_world(world.key.clone());
    player.has_permission_in(&game_mode_permission(game_mode), &context)
}

/// Permission that makes `/gamemode` visible: any single game-mode permission.
pub fn visible_permission() -> PermissionExpr {
    PermissionExpr::Any(GAME_MODES.into_iter().map(game_mode_permission).collect())
}

fn game_mode_permission(game_mode: GameType) -> PermissionExpr {
    let root = Identifier::vanilla_static("command.gamemode");
    let mode = Identifier::vanilla(format!("command.gamemode.{}", game_mode.name()));
    PermissionExpr::scoped_key(root, mode)
}

/// Translation of a game mode's display name.
#[must_use]
pub const fn game_mode_translation(game_mode: GameType) -> &'static Translation<0> {
    match game_mode {
        GameType::Survival => &translations::GAME_MODE_SURVIVAL,
        GameType::Creative => &translations::GAME_MODE_CREATIVE,
        GameType::Adventure => &translations::GAME_MODE_ADVENTURE,
        GameType::Spectator => &translations::GAME_MODE_SPECTATOR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permission::{PermissionEntry, PermissionKey, PermissionSet};

    fn permission_key(value: &str) -> PermissionKey {
        PermissionKey::parse(value).expect("test permission key should parse")
    }

    fn permissions(entries: impl IntoIterator<Item = PermissionEntry>) -> PermissionSet {
        PermissionSet::from_entries(entries)
    }

    fn allow(value: &str) -> PermissionEntry {
        PermissionEntry::allow(permission_key(value))
    }

    fn deny(value: &str) -> PermissionEntry {
        PermissionEntry::deny(permission_key(value))
    }

    fn allows_mode(permissions: &PermissionSet, game_mode: GameType) -> bool {
        permissions.allows(&game_mode_permission(game_mode))
    }

    #[test]
    fn scoped_game_mode_permissions_preserve_root_and_child_rules() {
        let root = permissions([allow("minecraft:command.gamemode")]);
        assert!(GAME_MODES.into_iter().all(|mode| allows_mode(&root, mode)));

        let creative_only = permissions([allow("minecraft:command.gamemode.creative")]);
        assert!(allows_mode(&creative_only, GameType::Creative));
        assert!(!allows_mode(&creative_only, GameType::Survival));

        let creative_denied = permissions([
            allow("minecraft:command.gamemode"),
            deny("minecraft:command.gamemode.creative"),
        ]);
        assert!(!allows_mode(&creative_denied, GameType::Creative));
        assert!(allows_mode(&creative_denied, GameType::Survival));

        let visible = visible_permission();
        assert!(creative_only.allows(&visible));

        let all_denied = permissions([
            allow("minecraft:command.gamemode"),
            deny("minecraft:command.gamemode.survival"),
            deny("minecraft:command.gamemode.creative"),
            deny("minecraft:command.gamemode.adventure"),
            deny("minecraft:command.gamemode.spectator"),
        ]);
        assert!(!all_denied.allows(&visible));
    }

    #[test]
    fn client_switcher_requires_at_least_one_allowed_mode() {
        let creative_only = permissions([allow("minecraft:command.gamemode.creative")]);
        assert!(any_game_mode_allowed(|mode| allows_mode(
            &creative_only,
            mode
        )));

        let none = PermissionSet::default();
        assert!(!any_game_mode_allowed(|mode| allows_mode(&none, mode)));

        let all_denied = permissions([
            allow("minecraft:command.gamemode"),
            deny("minecraft:command.gamemode.survival"),
            deny("minecraft:command.gamemode.creative"),
            deny("minecraft:command.gamemode.adventure"),
            deny("minecraft:command.gamemode.spectator"),
        ]);
        assert!(!any_game_mode_allowed(|mode| allows_mode(
            &all_denied,
            mode
        )));
    }
}
