//! Drawing: turns the world and Run's skeleton into lines and circles.

use crate::run::Run;
use crate::world::World;
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, StrokeKind, pos2, vec2};

const LINE: Color32 = Color32::from_rgb(150, 150, 150);
const INK: Color32 = Color32::from_rgb(38, 42, 54);
/// The arm and leg on his far side are paler, which gives him some depth.
const FAR_INK: Color32 = Color32::from_rgb(98, 104, 120);
const SCARF: Color32 = Color32::from_rgb(222, 68, 52);
/// His eye, and a thin outline that keeps him visible on dark windows.
const PALE: Color32 = Color32::from_rgb(247, 245, 240);
const FLAG: Color32 = Color32::from_rgb(240, 170, 40);
const OUTLINE: f32 = 3.0;

/// How big Run is on the screen. At half size he is as tall as two lines of text.
pub const SCALE: f32 = 0.5;

/// Paints in Run's own units, and shrinks everything to the size of the screen.
struct Brush<'a> {
    painter: &'a Painter,
}

impl Brush<'_> {
    fn line(&self, from: Pos2, to: Pos2, width: f32, color: Color32) {
        let stroke = Stroke::new(width * SCALE, color);
        self.painter
            .line_segment([from * SCALE, to * SCALE], stroke);
    }

    fn dot(&self, centre: Pos2, radius: f32, color: Color32) {
        self.painter
            .circle_filled(centre * SCALE, radius * SCALE, color);
    }

    /// Thick lines with a dot on every joint, so that the ends are round.
    fn limb(&self, joints: &[Pos2], width: f32, color: Color32) {
        for pair in joints.windows(2) {
            self.line(pair[0], pair[1], width, color);
        }
        for joint in joints {
            self.dot(*joint, width / 2.0, color);
        }
    }
}

/// Everything that isn't drawn stays see-through, so the desktop shows behind it.
pub fn scene(painter: &Painter, world: &World, run: &Run) {
    for area in &world.boxes {
        let outline = Stroke::new(1.0, LINE);
        painter.rect_stroke(*area * SCALE, 2.0, outline, StrokeKind::Inside);
    }
    let brush = Brush { painter };
    for x in &world.pipes {
        brush.line(pos2(*x, 0.0), pos2(*x, world.size.y), 2.0, LINE);
    }
    flag(&brush, run.mind.destination.place);
    if let Some(rope) = run.rope {
        let hand = run.skeleton().near_arm[2];
        let end = hand + (rope.hook - hand) * rope.flown;
        brush.line(hand, end, 3.4, PALE);
        brush.line(hand, end, 1.6, INK);
        brush.dot(end, 3.4, INK);
    }
    figure(&brush, run);
}

/// A small flag marks the place he is trying to reach.
fn flag(brush: &Brush, foot: Pos2) {
    let top = foot - vec2(0.0, 30.0);
    brush.line(foot, top, 4.5, PALE);
    brush.line(foot, top, 2.4, FAR_INK);
    let cloth = [top, top + vec2(18.0, 6.0), top + vec2(0.0, 12.0)].map(|p| p * SCALE);
    let edge = Stroke::new(0.8, PALE);
    brush
        .painter
        .add(Shape::convex_polygon(cloth.to_vec(), FLAG, edge));
}

fn figure(brush: &Brush, run: &Run) {
    let body = run.skeleton();
    let torso = [body.hip, body.neck];
    let parts: [(&[Pos2], f32, Color32); 5] = [
        (&body.far_arm, 4.4, FAR_INK),
        (&body.far_leg, 5.4, FAR_INK),
        (&body.near_leg, 5.8, INK),
        (&torso, 8.5, INK),
        (&body.near_arm, 4.6, INK),
    ];

    for (joints, width, _) in parts {
        brush.limb(joints, width + OUTLINE, PALE);
    }
    brush.dot(body.head, 7.6 + OUTLINE / 2.0, PALE);

    for (joints, width, color) in parts {
        brush.limb(joints, width, color);
    }
    brush.dot(body.head, 7.6, INK);
    scarf(brush, &run.scarf.points);
    // The near arm once more, because it hangs in front of the scarf.
    brush.limb(&body.near_arm, 4.6, INK);

    if run.eyes_closed {
        let half = vec2(1.8, 0.0);
        brush.line(body.eye - half, body.eye + half, 1.4, PALE);
    } else {
        brush.dot(body.eye, 1.9, PALE);
    }
}

/// Wide at the neck, narrow at the tail.
fn scarf(brush: &Brush, points: &[Pos2]) {
    brush.dot(points[0], 4.8, SCARF);
    for (i, pair) in points.windows(2).enumerate() {
        brush.limb(pair, 5.8 - 0.4 * i as f32, SCARF);
    }
}
