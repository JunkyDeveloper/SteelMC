use std::sync::Arc;
use std::sync::Weak;

use steel_registry::init_vanilla_registry;
use steel_utils::{ChunkPos, types::UpdateFlags};

use super::*;
use crate::entity::entities::objects::vehicles::MinecartEntity;
use crate::entity::entities::objects::vehicles::abstract_minecart::Parts as _;
use crate::entity::entities::objects::vehicles::test_support::test_world;
use crate::entity::{Entity, SharedEntity};

#[test]
fn known_movement_handles_nan_and_infinity_like_vanilla() {
    assert_eq!(
        MinecartBehavior::known_movement(DVec3::new(5.0, -0.75, -7.0)),
        DVec3::new(0.4, -0.75, -0.4),
    );

    for movement in [
        DVec3::new(f64::NAN, 0.2, 0.3),
        DVec3::new(0.1, f64::NAN, 0.3),
        DVec3::new(0.1, 0.2, f64::NAN),
    ] {
        assert_eq!(MinecartBehavior::known_movement(movement), DVec3::ZERO);
    }

    assert_eq!(
        MinecartBehavior::known_movement(DVec3::new(
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        )),
        DVec3::new(0.4, f64::INFINITY, -0.4),
    );
}




#[test]
fn rotation_flip_boundaries_are_asymmetric() {
    init_vanilla_registry();

    for (initial_yaw, expected_yaw, expected_flipped) in [
        (-170.0, -170.0, false),
        (170.0, 350.0, true),
        (-170.25, 9.75, true),
        (169.75, 169.75, false),
    ] {
        let cart = MinecartEntity::new(&vanilla_entities::MINECART, 1, DVec3::ZERO, Weak::new());
        cart.set_old_position_to_current();
        cart.base().set_old_rotation((0.0, 0.0));
        cart.set_rotation((initial_yaw, 35.0));
        cart.abstract_minecart().set_flipped(false);

        MinecartBehavior::update_rotation_from_movement(&cart.abstract_minecart());

        assert_eq!(
            cart.abstract_minecart().is_flipped(),
            expected_flipped,
            "starting yaw: {initial_yaw}",
        );
        assert_eq!(cart.rotation(), (expected_yaw, 0.0));
    }
}
