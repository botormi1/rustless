//! Drawing: turns the world and Run's skeleton into ink.
//!
//! There are only three colours: ink, a pale edge that keeps him visible on dark
//! windows, and pink for his scarf and for the flag that he is after.

use crate::mind::Gesture;
use crate::run::{Action, Run};
use crate::touch::Touch;
use crate::world::World;
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};

const LINE: Color32 = Color32::from_rgb(150, 150, 150);
const INK: Color32 = Color32::from_rgb(20, 20, 28);
/// The arm and leg on his far side are a little paler, which gives him some depth.
const FAR_INK: Color32 = Color32::from_rgb(62, 62, 78);
const PINK: Color32 = Color32::from_rgb(255, 79, 163);
/// The end of the scarf, and the fold where it leaves his neck.
const DEEP_PINK: Color32 = Color32::from_rgb(214, 40, 122);
const PALE: Color32 = Color32::from_rgb(255, 252, 248);
/// How wide the pale edge is, both sides together.
const OUTLINE: f32 = 3.2;

/// How big Run is on the screen. At half size he is as tall as two lines of text.
pub const SCALE: f32 = 0.5;

/// Paints in Run's own units, and shrinks everything to the size of the screen.
struct Brush<'a> {
    painter: &'a Painter,
    /// Lines get thicker when he comes closer to the glass.
    closeness: f32,
}

impl Brush<'_> {
    fn dot(&self, centre: Pos2, width: f32, color: Color32) {
        let radius = width / 2.0 * self.closeness * SCALE;
        self.painter.circle_filled(centre * SCALE, radius, color);
    }

    fn shape(&self, corners: &[Pos2], color: Color32) {
        let corners = corners.iter().map(|corner| *corner * SCALE).collect();
        let no_edge = Stroke::NONE;
        self.painter
            .add(Shape::convex_polygon(corners, color, no_edge));
    }

    /// A brush stroke through some points. Every point has its own width, so that
    /// a stroke can swell and end in a thin tip.
    fn stroke(&self, points: &[Pos2], widths: &[f32], color: Color32) {
        for i in 1..points.len() {
            let (from, to) = (points[i - 1], points[i]);
            // The dots below are enough for points in the same place.
            if from.distance(to) < 0.2 {
                continue;
            }
            let side = (to - from).normalized().rot90() * self.closeness / 2.0;
            let (start, end) = (side * widths[i - 1], side * widths[i]);
            self.shape(&[from + start, to + end, to - end, from - start], color);
        }
        for (point, width) in points.iter().zip(widths) {
            self.dot(*point, *width, color);
        }
    }

    /// The same stroke, a bit wider, to go underneath.
    fn pale_edge(&self, points: &[Pos2], widths: &[f32]) {
        let wider: Vec<f32> = widths.iter().map(|width| width + OUTLINE).collect();
        self.stroke(points, &wider, PALE);
    }

    fn edged_stroke(&self, points: &[Pos2], widths: &[f32], color: Color32) {
        self.pale_edge(points, widths);
        self.stroke(points, widths, color);
    }
}

/// Everything that isn't drawn stays see-through, so the desktop shows behind it.
pub fn scene(painter: &Painter, world: &World, run: &Run) {
    for area in &world.boxes {
        let outline = Stroke::new(1.0, LINE);
        painter.rect_stroke(*area * SCALE, 2.0, outline, StrokeKind::Inside);
    }
    for x in &world.pipes {
        let ends = [pos2(*x, 0.0) * SCALE, pos2(*x, world.size.y) * SCALE];
        painter.line_segment(ends, Stroke::new(1.0, LINE));
    }
    let brush = Brush {
        painter,
        closeness: 1.0,
    };
    flag(&brush, run.mind.flag, run.breath);
    marks(&brush, &run.touch);
    if let Some(rope) = run.rope {
        let hand = run.skeleton().near_arm[2];
        let end = hand + (rope.hook - hand) * rope.flown;
        brush.edged_stroke(&[hand, end], &[1.6, 1.6], INK);
        brush.edged_stroke(&[end, end], &[6.0, 6.0], INK);
    }
    let brush = Brush {
        painter,
        closeness: run.closeness(),
    };
    figure(&brush, run);
}

/// The desktop's answer to him: edges that give, and flying drops of ink.
fn marks(brush: &Brush, touch: &Touch) {
    for edge in &touch.edges {
        let line = edge.line();
        // Thickest in the middle, like one stroke with a full brush.
        let middle = (line.len() - 1) as f32 / 2.0;
        let width = |i: usize| 4.0 - 3.0 * (i as f32 / middle - 1.0).abs();
        let widths: Vec<f32> = (0..line.len()).map(width).collect();
        // `stroke` overlaps itself, so fade the width instead of the colour.
        let widths: Vec<f32> = widths.iter().map(|w| w * edge.visibility()).collect();
        if edge.visibility() > 0.2 {
            brush.edged_stroke(&line, &widths, INK);
        }
    }
    for drop in &touch.drops {
        brush.dot(drop.place, 2.0 * drop.radius() + 1.4, PALE);
        brush.dot(drop.place, 2.0 * drop.radius(), INK);
    }
}

/// A small pink flag marks the place he is trying to reach.
fn flag(brush: &Brush, foot: Pos2, time: f32) {
    let top = foot - vec2(0.0, 32.0);
    let wave = (time * std::f32::consts::TAU).sin();
    let cloth = [
        top + vec2(0.0, 5.0),
        top + vec2(9.0, 4.0 + wave),
        top + vec2(20.0, 7.0 - wave),
    ];
    brush.pale_edge(&[foot, top], &[3.4, 2.0]);
    brush.edged_stroke(&cloth, &[10.0, 7.0, 1.0], PINK);
    brush.stroke(&[foot, top], &[3.4, 2.0], INK);
}

fn figure(brush: &Brush, run: &Run) {
    let body = run.skeleton();
    // Forwards and up, as his head sees it.
    let ahead = body.ahead;
    let up = vec2(ahead.y, -ahead.x) * run.visible_turn().signum();

    let waist = body.hip + (body.neck - body.hip) * 0.45;
    let near = brush.closeness;
    let far_shoe = shoe(body.far_leg, run.visible_turn() * near);
    let near_shoe = shoe(body.near_leg, run.visible_turn() * near);
    // Full at the shoulder or hip, thin at the wrist or ankle.
    let strokes: [(&[Pos2], &[f32], Color32); 6] = [
        (&body.far_arm, &[4.6, 4.2, 2.6], FAR_INK),
        (&body.far_leg, &[7.0, 5.0, 3.2], FAR_INK),
        (&far_shoe, &[3.6, 1.6], FAR_INK),
        (&body.near_leg, &[8.0, 5.6, 3.4], INK),
        (&near_shoe, &[4.0, 1.6], INK),
        (&[body.neck, waist, body.hip], &[9.0, 7.0, 7.6], INK),
    ];
    let near_arm = [5.4, 4.6, 3.0];

    // All the pale edges go first, so that no part of him is cut up by them.
    for (points, widths, _) in strokes {
        brush.pale_edge(points, widths);
    }
    brush.pale_edge(&body.near_arm, &near_arm);
    let hair = hair(run, body.head, ahead * near, up * near);
    for tuft in &hair {
        brush.pale_edge(tuft, &[6.0, 4.0, 1.0]);
    }
    brush.dot(body.head, 18.0 + OUTLINE, PALE);
    scarf_edge(brush, &run.scarf.points);

    scarf(brush, &run.scarf.points);
    for (points, widths, color) in strokes {
        brush.stroke(points, widths, color);
    }
    brush.dot(body.head, 18.0, INK);
    for tuft in &hair {
        brush.stroke(tuft, &[6.0, 4.0, 1.0], INK);
    }
    // The knot goes around his neck, over the end of the scarf.
    let knot = [
        body.neck - ahead * 3.4 * near,
        body.neck + ahead * 3.4 * near,
    ];
    brush.stroke(&knot, &[6.4, 6.4], PINK);
    brush.stroke(&body.near_arm, &near_arm, INK);
    eyes(brush, run, body.eye, ahead);
    if let Action::Act(Gesture::Knock, _) = run.action {
        knocks(brush, body.near_arm[2], run.action_time);
    }
}

/// A pointed foot, a short stroke forwards from the ankle.
fn shoe(leg: [Pos2; 3], turn: f32) -> [Pos2; 2] {
    let shin = (leg[2] - leg[1]).normalized();
    [leg[2], leg[2] + shin.rot90() * -6.0 * turn]
}

/// Three strokes of hair. They stream back with his speed, like the scarf.
fn hair(run: &Run, head: Pos2, ahead: Vec2, up: Vec2) -> [[Pos2; 3]; 3] {
    let wind = -run.velocity / 290.0 * 4.0;
    let bob = (run.stride * std::f32::consts::TAU * 2.0).sin();
    [0.0, 1.0, 2.0].map(|i| {
        let root = head + up * (6.0 - 2.5 * i) - ahead * (2.0 + 1.5 * i);
        let tip = root - ahead * (8.5 - i) + up * (4.5 - 3.0 * i + bob) + wind;
        let middle = root + (tip - root) * 0.5 + up * 1.6;
        [root, middle, tip]
    })
}

/// Narrow and determined, but both eyes show when he looks at you.
fn eyes(brush: &Brush, run: &Run, eye: Pos2, ahead: Vec2) {
    let height = if run.eyes_closed { 1.2 } else { 3.4 };
    let apart = if run.faces_us() { 2.9 } else { 0.0 };
    for side in [-1.0, 1.0] {
        let centre = eye + ahead * apart * side * brush.closeness;
        let half = ahead * 1.0 * brush.closeness;
        brush.stroke(&[centre - half, centre + half], &[height, height], PALE);
    }
}

/// Little lines around his fist when he knocks on the glass.
fn knocks(brush: &Brush, fist: Pos2, time: f32) {
    if knock(time) < 0.5 {
        return;
    }
    for angle in [-2.4_f32, -1.57, -0.74] {
        let way = Vec2::angled(angle) * brush.closeness;
        let tick = [fist + way * 6.0, fist + way * 11.0];
        brush.edged_stroke(&tick, &[1.8, 1.0], INK);
    }
}

/// 1.0 when his fist hits the glass: three quick knocks, a pause, and again.
pub fn knock(time: f32) -> f32 {
    let beat = (time - 0.7).rem_euclid(1.5);
    if time < 0.7 || beat > 0.66 {
        return 0.0;
    }
    (beat / 0.22 * std::f32::consts::PI).sin().abs()
}

/// Narrow at the neck, full in the middle, and a thin tail.
fn scarf_widths(count: usize) -> Vec<f32> {
    let width = |i: usize| {
        let along = i as f32 / (count - 1) as f32;
        5.0 + 6.0 * (along * 3.0).sin().max(0.0) - 2.5 * along
    };
    (0..count).map(width).collect()
}

fn scarf_edge(brush: &Brush, points: &[Pos2]) {
    brush.pale_edge(points, &scarf_widths(points.len()));
}

fn scarf(brush: &Brush, points: &[Pos2]) {
    let widths = scarf_widths(points.len());
    brush.stroke(points, &widths, PINK);
    // The last bit is darker, as if the brush had dipped there first.
    let tail = points.len() - 3;
    brush.stroke(&points[tail..], &widths[tail..], DEEP_PINK);
}
