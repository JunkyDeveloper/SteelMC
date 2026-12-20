use std::{
    mem,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::Poll,
};

use tokio::runtime::Builder;

use steel_registry::{
    RegistryExt,
    data_components::vanilla_components::SeededContainerLoot, vanilla_blocks,
};
use steel_utils::{BlockPos, ChunkPos, Identifier, types::UpdateFlags};

use super::{
    test_connection, test_player_with_connection,
    test_server,
};
use crate::{
    bootstrap::init_globals,
    entity::EntityMethods as _,
    inventory::lock::ContainerLockGuard,
    loot::{LOOT_TABLES, OperationError},
    permission::PermissionSubjectIndex,
    player::ResetReason,
    test_support::{fresh_test_world, insert_ready_full_chunk, use_block},
};

const POS: BlockPos = BlockPos::new(8, 64, 8);
