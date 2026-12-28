//! Drawing: turns the world and Run's skeleton into lines and circles.

use crate::run::Run;
use crate::world::World;
use eframe::egui::{Color32, Painter, Pos2, Stroke, pos2, vec2};

const LINE: Color32 = Color32::from_rgb(150, 150, 150);
const INK: Color32 = Color32::from_rgb(38, 42, 54);
/// The arm and leg on his far side are paler, which gives him some depth.
const FAR_INK: Color32 = Color32::from_rgb(98, 104, 120);
const SCARF: Color32 = Color32::from_rgb(222, 68, 52);
/// His eye, and a thin outline that keeps him visible on dark windows.
const PALE: Color32 = Color32::from_rgb(247, 245, 240);
const OUTLINE: f32 = 2.4;

/// Everything that isn't drawn stays see-through, so the desktop shows behind it.
pub fn scene(painter: &Painter, world: &World, run: &Run) {
    for platform in &world.platforms {
        let ends = [
            pos2(platform.left, platform.y),
            pos2(platform.right, platform.y),
        ];
        painter.line_segment(ends, Stroke::new(2.0, LINE));
    }
    figure(painter, run);
}

fn figure(painter: &Painter, run: &Run) {
    let body = run.skeleton();
    let torso = [body.hip, body.neck];
    let parts: [(&[Pos2], f32, Color32); 5] = [
        (&body.far_arm, 4.2, FAR_INK),
        (&body.far_leg, 5.2, FAR_INK),
        (&body.near_leg, 5.6, INK),
        (&torso, 8.5, INK),
        (&body.near_arm, 4.4, INK),
    ];

    for (joints, width, _) in parts {
        limb(painter, joints, width + OUTLINE, PALE);
    }
    painter.circle_filled(body.head, 7.6 + OUTLINE / 2.0, PALE);

    for (joints, width, color) in parts {
        limb(painter, joints, width, color);
    }
    painter.circle_filled(body.head, 7.6, INK);
    scarf(painter, &run.scarf.points);
    // The near arm once more, because it hangs in front of the scarf.
    limb(painter, &body.near_arm, 4.4, INK);

    if run.eyes_closed {
        let half = vec2(1.6, 0.0);
        painter.line_segment([body.eye - half, body.eye + half], Stroke::new(1.0, PALE));
    } else {
        painter.circle_filled(body.eye, 1.7, PALE);
    }
}

/// Thick lines with a dot on every joint, so that the ends are round.
fn limb(painter: &Painter, joints: &[Pos2], width: f32, color: Color32) {
    for pair in joints.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(width, color));
    }
    for joint in joints {
        painter.circle_filled(*joint, width / 2.0, color);
    }
}

/// Wide at the neck, narrow at the tail.
fn scarf(painter: &Painter, points: &[Pos2]) {
    painter.circle_filled(points[0], 4.6, SCARF);
    for (i, pair) in points.windows(2).enumerate() {
        limb(painter, pair, 5.4 - 0.4 * i as f32, SCARF);
    }
}
