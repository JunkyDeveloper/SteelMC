//! Signal getter tests that need vanilla block behaviors.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::{AttachFace, BlockStateProperties};
use steel_registry::{init_vanilla_registry, vanilla_blocks};
use steel_utils::{BlockPos, BlockStateId, Direction};

use steel_core::behavior::init_behaviors;
use steel_core::test_support::TestLevel;
use steel_core::world::SignalGetter as _;

fn signal_level(states: &[(BlockPos, BlockStateId)]) -> TestLevel {
    states
        .iter()
        .fold(TestLevel::default(), |level, &(pos, state)| {
            level.with_block(pos, state)
        })
}

#[test]
fn powered_button_directly_powers_its_support_block() {
    init_vanilla_registry();
    init_behaviors();
    let target = BlockPos::new(4, 64, -3);
    let button = vanilla_blocks::STONE_BUTTON
        .default_state()
        .set_value(&BlockStateProperties::ATTACH_FACE, AttachFace::Ceiling)
        .set_value(&BlockStateProperties::POWERED, true);
    let level = signal_level(&[
        (target, vanilla_blocks::STONE.default_state()),
        (target.below(), button),
    ]);

    assert_eq!(level.get_direct_signal_to(target), 15);
    assert_eq!(level.get_signal(target, Direction::East), 15);
}

#[test]
fn non_conductor_does_not_relay_direct_signal() {
    init_vanilla_registry();
    init_behaviors();
    let target = BlockPos::new(4, 64, -3);
    let button = vanilla_blocks::STONE_BUTTON
        .default_state()
        .set_value(&BlockStateProperties::ATTACH_FACE, AttachFace::Ceiling)
        .set_value(&BlockStateProperties::POWERED, true);
    let level = signal_level(&[
        (target, vanilla_blocks::GLASS.default_state()),
        (target.below(), button),
    ]);

    assert_eq!(level.get_direct_signal_to(target), 15);
    assert_eq!(level.get_signal(target, Direction::East), 0);
}

#[test]
fn control_input_special_cases_redstone_block_and_wire() {
    init_vanilla_registry();
    init_behaviors();
    let redstone_block_pos = BlockPos::new(0, 64, 0);
    let wire_pos = redstone_block_pos.east();
    let wire = vanilla_blocks::REDSTONE_WIRE
        .default_state()
        .set_value(&BlockStateProperties::POWER, 7_u8);
    let level = signal_level(&[
        (
            redstone_block_pos,
            vanilla_blocks::REDSTONE_BLOCK.default_state(),
        ),
        (wire_pos, wire),
    ]);

    assert_eq!(
        level.get_control_input_signal(redstone_block_pos, Direction::North, false),
        15
    );
    assert_eq!(level.get_signal(redstone_block_pos, Direction::Down), 15);
    assert_eq!(
        level.get_best_own_or_neighbour_signal(redstone_block_pos),
        15
    );
    assert_eq!(
        level.get_control_input_signal(wire_pos, Direction::North, false),
        7
    );
    assert_eq!(
        level.get_control_input_signal(redstone_block_pos, Direction::North, true),
        0
    );
}
