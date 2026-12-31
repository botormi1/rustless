//! Drawing: turns the world and Run's skeleton into ink.
//!
//! There are only three colours: ink, a pale edge that keeps him visible on dark
//! windows, and pink for his scarf and for the flag that he is after.

use crate::feelings::Kind;
use crate::mind::Gesture;
use crate::parkour::Landing;
use crate::pose::HEAD_RADIUS;
use crate::route::Hold;
use crate::run::{Action, Run};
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
}

impl Brush<'_> {
    fn dot(&self, centre: Pos2, width: f32, color: Color32) {
        let radius = width / 2.0 * SCALE;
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
            // The dots below are enough for points this close. Shorter pieces get spikes.
            if from.distance(to) < 1.2 {
                continue;
            }
            let side = (to - from).normalized().rot90() / 2.0;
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
    // Real windows can be seen already. Only the practice course has to be drawn.
    if world.is_practice {
        for area in &world.boxes {
            let outline = Stroke::new(1.0, LINE);
            painter.rect_stroke(*area * SCALE, 2.0, outline, StrokeKind::Inside);
        }
        for post in &world.posts {
            let ends = [pos2(post.x, 0.0) * SCALE, pos2(post.x, post.bottom) * SCALE];
            painter.line_segment(ends, Stroke::new(1.0, LINE));
        }
    }
    let brush = Brush { painter };
    let place = run.mind.flag;
    match world.bar_above(place) {
        // Under the top bar it hangs upside down, in reach of his hands.
        Some(bar) => flag(&brush, pos2(place.x, bar), 1.0, run.breath),
        None => flag(&brush, place, -1.0, run.breath),
    }
    if let Some(rope) = run.rope {
        // Pink like his scarf, so that nobody takes it for a very long arm.
        let hand = run.skeleton().near_arm[2];
        let end = hand + (rope.hook - hand) * rope.flown;
        brush.edged_stroke(&[hand, end], &[1.8, 1.8], PINK);
        brush.edged_stroke(&[end, end], &[5.0, 5.0], DEEP_PINK);
    }
    figure(&brush, run);
}

/// A small pink flag marks the place he is trying to reach.
fn flag(brush: &Brush, foot: Pos2, up_or_down: f32, time: f32) {
    let top = foot + vec2(0.0, 32.0 * up_or_down);
    let wave = (time * std::f32::consts::TAU).sin();
    let cloth = [
        top - vec2(0.0, 5.0 * up_or_down),
        top + vec2(9.0, wave - 4.0 * up_or_down),
        top + vec2(20.0, -wave - 7.0 * up_or_down),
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

    // Broad shoulders and a narrow waist, because he trains every day.
    let chest = body.neck + (body.hip - body.neck) * 0.25;
    let waist = body.neck + (body.hip - body.neck) * 0.7;
    let far_shoe = shoe(body.far_leg, run.visible_turn());
    let near_shoe = shoe(body.near_leg, run.visible_turn());
    let strokes: [(&[Pos2], &[f32], Color32); 6] = [
        (&body.far_arm, &[4.8, 4.2, 3.6], FAR_INK),
        (&body.far_leg, &[7.0, 5.4, 4.2], FAR_INK),
        (&far_shoe, &[4.4, 3.2], FAR_INK),
        (&body.near_leg, &[7.6, 5.8, 4.4], INK),
        (&near_shoe, &[4.8, 3.4], INK),
        (&[chest, waist, body.hip], &[11.0, 7.4, 7.6], INK),
    ];
    let near_arm = [5.4, 4.6, 4.0];
    let head = 2.0 * HEAD_RADIUS;

    // All the pale edges go first, so that no part of him is cut up by them.
    scarf_edge(brush, &run.scarf.points);
    for (points, widths, _) in strokes {
        brush.pale_edge(points, widths);
    }
    brush.pale_edge(&body.near_arm, &near_arm);
    let hair = hair(run, body.head, ahead, up);
    for tuft in &hair {
        brush.pale_edge(tuft, &HAIR);
    }
    brush.dot(body.head, head + OUTLINE, PALE);

    scarf(brush, &run.scarf.points);
    for (points, widths, color) in strokes {
        brush.stroke(points, widths, color);
    }
    brush.dot(body.head, head, INK);
    for tuft in &hair {
        brush.stroke(tuft, &HAIR, INK);
    }
    // The knot goes around his neck, over the end of the scarf.
    let knot = [body.neck - ahead * 3.6, body.neck + ahead * 3.6];
    brush.stroke(&knot, &[6.4, 6.4], PINK);
    // A thin line of light keeps the arm apart from the body it swings across.
    brush.stroke(&body.near_arm, &near_arm.map(|width| width + 1.4), FAR_INK);
    brush.stroke(&body.near_arm, &near_arm, INK);
    eyes(
        brush,
        body.eye,
        ahead * run.visible_turn().abs(),
        up,
        Mood::of(run),
    );
}

/// A small foot, a short stroke forwards from the ankle.
fn shoe(leg: [Pos2; 3], turn: f32) -> [Pos2; 2] {
    let shin = (leg[2] - leg[1]).normalized();
    [leg[2], leg[2] + shin.rot90() * 5.0 * turn]
}

/// How wide a tuft of hair is, from its root to its tip.
const HAIR: [f32; 3] = [7.0, 4.6, 1.0];

/// Three tufts of hair. They stream back with his speed, like the scarf.
fn hair(run: &Run, head: Pos2, ahead: Vec2, up: Vec2) -> [[Pos2; 3]; 3] {
    let wind = -run.velocity / 290.0 * 3.0;
    let bob = (run.stride * std::f32::consts::TAU * 2.0).sin();
    [0.0, 1.0, 2.0].map(|i| {
        let root = head + up * (7.0 - 3.0 * i) - ahead * (2.0 + 1.8 * i);
        let tip = root - ahead * (9.0 - i) + up * (4.0 - 3.0 * i + bob) + wind;
        let middle = root + (tip - root) * 0.5 + up * 1.4;
        [root, middle, tip]
    })
}

/// His eyes are the only face he has, so they have to say it all.
#[derive(Clone, Copy, PartialEq)]
enum Mood {
    Calm,
    /// Narrow eyes for hard work.
    Keen,
    /// Wide eyes for a deep drop.
    Startled,
    Tired,
    /// Eyes shut with joy, like two little arches.
    Happy,
    Asleep,
}

impl Mood {
    fn of(run: &Run) -> Mood {
        match run.action {
            Action::Act(Gesture::Cheer, _)
            | Action::Hang {
                hold: Hold::OneHand,
                ..
            } => Mood::Happy,
            _ if run.eyes_closed => Mood::Asleep,
            // Half closed, as if he was a bit bored.
            Action::Act(Gesture::ActCasual, _) => Mood::Tired,
            Action::Slip { .. }
            | Action::Fallen { .. }
            | Action::Act(Gesture::Teeter | Gesture::Brace, _)
            | Action::Hang {
                hold: Hold::Caught, ..
            } => Mood::Startled,
            // Open and calm, whatever he feels: did you see that?
            Action::Act(Gesture::LookAtYou, _) => Mood::Calm,
            // From the slip to the ground.
            Action::Fly { leap, .. } if leap.landing == Landing::Bottom => Mood::Startled,
            Action::Fly { .. } if run.velocity.y > 330.0 => Mood::Startled,
            _ if run.mind.energy < 0.3 => Mood::Tired,
            _ if run.mind.feelings.leading() == Some(Kind::Cross) => Mood::Keen,
            Action::PullUp { .. } | Action::WindUp { .. } | Action::Climb { .. } => Mood::Keen,
            _ => Mood::Calm,
        }
    }
}

fn eyes(brush: &Brush, middle: Pos2, ahead: Vec2, up: Vec2, mood: Mood) {
    let height = match mood {
        Mood::Calm => 3.0,
        Mood::Keen => 1.4,
        Mood::Startled => 4.6,
        Mood::Tired => 0.8,
        Mood::Happy | Mood::Asleep => 0.0,
    };
    for side in [-1.0, 1.0] {
        let centre = middle + ahead * 2.7 * side;
        match mood {
            Mood::Happy => {
                let corner = |way: f32| centre + ahead * 1.7 * way - up * 0.8;
                let arch = [corner(-1.0), centre + up * 1.2, corner(1.0)];
                brush.stroke(&arch, &[1.5, 1.5, 1.5], PALE);
            }
            Mood::Asleep => {
                let lid = [centre - ahead * 1.5, centre + ahead * 1.5];
                brush.stroke(&lid, &[1.3, 1.3], PALE);
            }
            _ => {
                // Heavy lids come down from above, so tired eyes sit lower.
                let low = centre - up * 1.5;
                brush.stroke(&[low, low + up * height], &[2.8, 2.8], PALE);
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_toes_point_the_way_he_goes() {
        let standing = [pos2(0.0, 0.0), pos2(1.0, 15.0), pos2(0.0, 30.0)];
        for turn in [-1.0, 1.0] {
            let [ankle, toes] = shoe(standing, turn);
            assert!((toes.x - ankle.x) * turn > 3.0);
        }
    }
}
