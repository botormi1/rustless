//! Big, clear poses for the moments when Run acts and doesn't just move.
//!
//! He is only as tall as a word on the screen, so a small gesture gets lost. In each
//! of these poses his arms are far away from his body, and the outline alone says what
//! he feels. When `look` is close to 0.0 he looks out of the screen, at you.

use crate::pose::{Arm, Pose, arm_to, mix, smooth, standing};
use eframe::egui::{Vec2, vec2};
use std::f32::consts::TAU;

fn arm(shoulder: f32, elbow: f32) -> Arm {
    Arm { shoulder, elbow }
}

/// Hanging from one hand as if it was nothing, with the other arm thrown out wide.
/// `grip` is what he holds. `panic` goes from 0.0 (look at me!) to 1.0 (oh no).
pub fn hanging_by_one_hand(grip: Vec2, time: f32, panic: f32) -> Pose {
    // Showing off he sways lazily. In a panic he kicks, and his free arm goes round.
    let sway = (time * 2.6).sin();
    let kick = (time * 3.2 * TAU).sin();
    let hip = grip + vec2(-12.5 + 1.5 * sway, -36.0);
    let lean = -0.22 + 0.05 * sway;
    let proud = Pose {
        hip,
        lean,
        nod: 0.2,
        look: 0.2,
        far_arm: arm(-1.75 + 0.12 * sway, -0.1),
        near_foot: hip + vec2(14.0 + 2.0 * sway, -17.0),
        far_foot: hip + vec2(1.0 - 2.0 * sway, -28.5),
        ..Pose::default()
    };

    let hip = grip + vec2(-13.0, -40.5);
    let lean = 0.0;
    let scared = Pose {
        hip,
        lean,
        nod: -0.1,
        look: 0.7,
        far_arm: arm(-1.6 + 0.5 * (time * 3.2 * TAU).cos(), 0.3),
        near_foot: hip + vec2(4.0 + 10.0 * kick, -25.0),
        far_foot: hip + vec2(-2.0 - 10.0 * kick, -24.0),
        ..Pose::default()
    };
    let mut pose = Pose::between(proud, scared, panic);
    pose.near_arm = arm_to(pose.hip, pose.lean, grip);
    pose
}

/// He has just landed on his bottom: legs out, hands behind him, very still.
pub fn sitting_stunned(time: f32) -> Pose {
    // The bump goes through him once: his feet fly up and his head nods.
    let bump = (1.0 - time / 0.45).clamp(0.0, 1.0).powi(2);
    // Only after a while does he dare to look up at you.
    let caught = smooth((time - 0.7) / 0.2);
    Pose {
        hip: vec2(-8.0, 4.0),
        lean: -0.42 + 0.3 * bump,
        nod: 0.15 + 0.45 * bump - 0.1 * caught,
        look: mix(0.8, 0.05, caught),
        near_foot: vec2(20.0, 1.0 + 9.0 * bump),
        far_foot: vec2(15.0, 3.0 + 12.0 * bump),
        near_arm: arm(-1.0, 0.05),
        far_arm: arm(-0.7, 0.1),
        ..Pose::default()
    }
}

/// He didn't fall. He is resting here, on purpose, and has been for a while.
pub fn acting_casual(time: f32, seconds: f32) -> Pose {
    // His toes tap, because lying still is hard.
    let tap = (time * 1.4 * TAU).sin().max(0.0) * smooth((time - 1.0) / 0.3);
    let lying = Pose {
        hip: vec2(-1.0, 4.0),
        lean: -1.12,
        nod: 0.75,
        look: 0.05,
        // One leg crossed over the other knee, one hand behind his head, and the other
        // elbow on the ground.
        near_foot: vec2(23.0, 13.0 + 3.0 * tap),
        far_foot: vec2(12.0, 0.0),
        near_arm: arm(-0.5, 1.9),
        far_arm: arm(2.2, 2.3),
        ..Pose::default()
    };
    let crouching = Pose {
        hip: vec2(-7.0, 14.0),
        lean: 0.6,
        near_arm: arm(-0.6, 0.3),
        far_arm: arm(0.5, 0.3),
        ..standing()
    };
    // A quick scramble into place, and time to get up again.
    let settled = Pose::between(sitting_stunned(9.0), lying, smooth(time / 0.35));
    Pose::between(settled, crouching, smooth((time - seconds + 0.35) / 0.35))
}

/// Both arms high and wide, and little jumps, because standing still is impossible.
pub fn cheering(time: f32) -> Pose {
    let jump = (time * 2.1).fract();
    let height = 9.0 * (4.0 * jump * (1.0 - jump)).powf(0.8);
    let up = height / 9.0;
    // His knees give a little each time he lands.
    let crouch = 5.0 * (1.0 - up).powi(3);
    Pose {
        hip: vec2(-1.0, 29.0 + height - crouch),
        lean: -0.06,
        nod: -0.05,
        look: 0.15,
        near_foot: vec2(8.0 + 3.0 * up, height),
        far_foot: vec2(-8.0 - 3.0 * up, height),
        near_arm: arm(2.0 + 0.2 * up, 0.1),
        far_arm: arm(-1.95 - 0.15 * up, -0.05),
        ..Pose::default()
    }
}
