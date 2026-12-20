//! Moved from `steel-kernel/src/fluid/collision.rs` tests; they need vanilla content.

use steel_registry::blocks::block_state_ext::BlockStateExt as _;
use steel_registry::blocks::properties::BlockStateProperties;
use steel_registry::{init_vanilla_registry, vanilla_blocks, vanilla_fluids};

use steel_core::behavior::{BlockStateBehaviorExt as _, init_behaviors};
use steel_core::fluid::collision::{can_hold_any_fluid_state, can_hold_specific_fluid};

#[test]
fn kelp_is_liquid_container_without_waterlogged_property() {
    init_vanilla_registry();
    init_behaviors();

    let kelp = vanilla_blocks::KELP.default_state();

    assert!(
        kelp.try_get_value(&BlockStateProperties::WATERLOGGED)
            .is_none()
    );
    assert!(kelp.is_liquid_container());
    assert!(can_hold_any_fluid_state(kelp));
    assert!(!can_hold_specific_fluid(kelp, &vanilla_fluids::WATER));
    assert!(!can_hold_specific_fluid(kelp, &vanilla_fluids::LAVA));
}
