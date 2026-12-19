//! Dispatcher construction from linked builtin commands plus startup extensions.

use linkme::distributed_slice;

use super::{
    CommandDispatcherBuilder, CommandRegistrationError, ENTITY_SELECTOR_ADVANCED_PERMISSION,
    ENTITY_SELECTOR_PERMISSION, RegisteredCommandDispatcher,
};
use crate::command::{CommandRegistry, execution::CommandSource};
use crate::permission::PermissionManager;

/// Registers a set of builtin commands; `steel-commands` provides Steel's vanilla set.
pub type BuiltinCommandRegistrar = fn(
    &mut CommandDispatcherBuilder<CommandSource>,
    &mut PermissionManager,
) -> Result<(), CommandRegistrationError>;

/// Builtin command sets linked into this build, registered before startup extensions.
#[distributed_slice]
pub static BUILTIN_COMMAND_REGISTRARS: [BuiltinCommandRegistrar];

/// Builds the dispatcher from every linked builtin set, then merges `extension_commands`.
pub fn create_registered_dispatcher(
    extension_commands: CommandRegistry,
    permissions: &mut PermissionManager,
) -> Result<RegisteredCommandDispatcher<CommandSource>, CommandRegistrationError> {
    let mut builder = CommandDispatcherBuilder::new();
    permissions.declare_permission(ENTITY_SELECTOR_PERMISSION)?;
    permissions.declare_permission(ENTITY_SELECTOR_ADVANCED_PERMISSION)?;
    for register in BUILTIN_COMMAND_REGISTRARS {
        register(&mut builder, permissions)?;
    }
    builder.extend(extension_commands.into_inner())?;
    let registered = {
        let declared_collections = permissions
            .declaring_collections()
            .ok_or(CommandRegistrationError::PermissionManagerNotDeclaring)?;
        builder.build_with_permissions(declared_collections)?
    };
    permissions.apply_command_declarations(
        registered.permissions.iter().cloned(),
        registered.collection_contributions(),
    )?;
    Ok(registered)
}
