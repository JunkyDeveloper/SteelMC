//! Vanilla `BedBlock` statics for finding where a sleeper stands up.

use std::sync::Arc;

use glam::DVec3;

use steel_utils::{BlockPos, Direction};

use crate::behavior::BlockStateBehaviorExt as _;
use crate::entity::{Entity, dismount_helper};
use crate::world::World;

pub fn find_standup_position(
    world: &Arc<World>,
    entity: &dyn Entity,
    forward_dir: Direction,
    block_pos: BlockPos,
) -> Option<DVec3> {
    find_standup_position_with_yaw(world, entity, forward_dir, block_pos, entity.rotation().0)
}

pub fn find_standup_position_with_yaw(
    world: &Arc<World>,
    entity: &dyn Entity,
    forward_dir: Direction,
    block_pos: BlockPos,
    yaw: f32,
) -> Option<DVec3> {
    let right = forward_dir.rotate_y_clockwise();
    let side = if right.is_facing_yaw(yaw) {
        right.opposite()
    } else {
        right
    };

    if world.get_block_state(block_pos.below()).is_bed() {
        find_bunk_bed_standup_position(world, entity, forward_dir, side, block_pos)
    } else {
        let offsets = bed_standup_offsets(forward_dir, side);

        if let Some(safe_pos) =
            find_standup_position_at_offset(world, entity, block_pos, &offsets, true)
        {
            return Some(safe_pos);
        }

        find_standup_position_at_offset(world, entity, block_pos, &offsets, false)
    }
}

fn find_bunk_bed_standup_position(
    world: &Arc<World>,
    entity: &dyn Entity,
    forward_dir: Direction,
    side_dir: Direction,
    block_pos: BlockPos,
) -> Option<DVec3> {
    let offsets = bed_surround_standup_offsets(forward_dir, side_dir);
    let below = block_pos.below();
    let above_offsets = bed_above_standup_offsets(forward_dir);

    for check_dangerous in [true, false] {
        for (pos, offsets) in [
            (block_pos, offsets.as_slice()),
            (below, offsets.as_slice()),
            (block_pos, above_offsets.as_slice()),
        ] {
            if let Some(pos) =
                find_standup_position_at_offset(world, entity, pos, offsets, check_dangerous)
            {
                return Some(pos);
            }
        }
    }

    None
}

fn find_standup_position_at_offset(
    world: &Arc<World>,
    entity: &dyn Entity,
    pos: BlockPos,
    offsets: &[(i32, i32)],
    check_dangerous: bool,
) -> Option<DVec3> {
    for &(off_x, off_z) in offsets {
        let offset_pos = BlockPos::new(pos.x() + off_x, pos.y(), pos.z() + off_z);
        if let Some(position) =
            dismount_helper::find_safe_dismount_location(world, entity, offset_pos, check_dangerous)
        {
            return Some(position);
        }
    }

    None
}

#[must_use]
const fn bed_standup_offsets(forward: Direction, side: Direction) -> [(i32, i32); 12] {
    let surround = bed_surround_standup_offsets(forward, side);
    let above = bed_above_standup_offsets(forward);

    [
        surround[0],
        surround[1],
        surround[2],
        surround[3],
        surround[4],
        surround[5],
        surround[6],
        surround[7],
        surround[8],
        surround[9],
        above[0],
        above[1],
    ]
}

#[must_use]
const fn bed_surround_standup_offsets(forward: Direction, side: Direction) -> [(i32, i32); 10] {
    let (fx, fz) = forward.offset_xz();
    let (sx, sz) = side.offset_xz();

    [
        (sx, sz),
        (sx - fx, sz - fz),
        (sx - fx * 2, sz - fz * 2),
        (-fx * 2, -fz * 2),
        (-sx - fx * 2, -sz - fz * 2),
        (-sx - fx, -sz - fz),
        (-sx, -sz),
        (-sx + fx, -sz + fz),
        (fx, fz),
        (sx + fx, sz + fz),
    ]
}

#[must_use]
const fn bed_above_standup_offsets(forward: Direction) -> [(i32, i32); 2] {
    let (fx, fz) = forward.offset_xz();
    [(0, 0), (-fx, -fz)]
}
