//! Drawing: turns the world and Run's skeleton into lines and circles.

use crate::run::Run;
use crate::world::World;
use eframe::egui::{Color32, Painter, Pos2, Stroke, pos2, vec2};

const PAPER: Color32 = Color32::from_rgb(247, 245, 240);
const LINE: Color32 = Color32::from_rgb(176, 172, 163);
const INK: Color32 = Color32::from_rgb(38, 42, 54);
/// The arm and leg on his far side are paler, which gives him some depth.
const FAR_INK: Color32 = Color32::from_rgb(98, 104, 120);
const SCARF: Color32 = Color32::from_rgb(222, 68, 52);

pub fn scene(painter: &Painter, world: &World, run: &Run) {
    painter.rect_filled(painter.clip_rect(), 0.0, PAPER);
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

    limb(painter, &body.far_arm, 4.2, FAR_INK);
    limb(painter, &body.far_leg, 5.2, FAR_INK);
    limb(painter, &body.near_leg, 5.6, INK);
    limb(painter, &[body.hip, body.neck], 8.5, INK);
    painter.circle_filled(body.head, 7.6, INK);
    scarf(painter, &run.scarf.points);
    limb(painter, &body.near_arm, 4.4, INK);

    if run.eyes_closed {
        let half = vec2(1.6, 0.0);
        painter.line_segment([body.eye - half, body.eye + half], Stroke::new(1.0, PAPER));
    } else {
        painter.circle_filled(body.eye, 1.7, PAPER);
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
