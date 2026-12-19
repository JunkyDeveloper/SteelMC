//! Difficulty change authorization shared by `/difficulty` and the client difficulty buttons.

use steel_utils::Identifier;

use crate::permission::{PermissionContext, PermissionExpr};
use crate::player::Player;
use crate::world::World;

/// Whether the player may change the difficulty, which also unlocks the client difficulty buttons.
pub fn player_can_change_difficulty(player: &Player, world: &World) -> bool {
    let context = PermissionContext::for_world(world.key.clone());
    player.has_permission_in(&difficulty_permission(), &context)
}

const fn difficulty_permission() -> PermissionExpr {
    PermissionExpr::key(Identifier::vanilla_static("command.difficulty"))
}

#[cfg(test)]
mod tests {
    use super::difficulty_permission;
    use crate::permission::{PermissionEntry, PermissionKey, PermissionSet};

    #[test]
    fn client_difficulty_permission_uses_the_command_root() {
        let permission = difficulty_permission();
        let allowed = PermissionSet::from_entries([PermissionEntry::allow(
            PermissionKey::parse("minecraft:command.difficulty")
                .expect("test permission should parse"),
        )]);
        let gamemode_only = PermissionSet::from_entries([PermissionEntry::allow(
            PermissionKey::parse("minecraft:command.gamemode")
                .expect("test permission should parse"),
        )]);

        assert!(allowed.allows(&permission));
        assert!(!gamemode_only.allows(&permission));
    }
}
