//! World tests that need vanilla block behaviors.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::{init_vanilla_registry, vanilla_blocks};
use steel_utils::types::UpdateFlags;
use steel_utils::{BlockPos, ChunkPos};

use steel_core::behavior::init_behaviors;
use steel_core::test_support::{fresh_test_world, insert_ready_full_chunk};

#[test]
fn unsupported_fire_placement_is_removed_and_published_once() {
    init_vanilla_registry();
    init_behaviors();

    let world_fixture = fresh_test_world("unsupported_fire_publication");
    let world = &world_fixture.world;
    let pos = BlockPos::new(2, 64, 0);
    let holder = insert_ready_full_chunk(world, ChunkPos::from_block_pos(pos));
    world.chunk_map.broadcast_changed_chunks();
    let revision = holder.packet_content_revision();

    assert!(world.get_block_state(pos).is_air());
    assert!(world.set_block(
        pos,
        vanilla_blocks::FIRE.default_state(),
        UpdateFlags::UPDATE_CLIENTS,
    ));
    assert!(world.get_block_state(pos).is_air());
    assert_eq!(holder.packet_content_revision(), revision + 1);
}
