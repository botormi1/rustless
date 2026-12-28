//! Turns the open windows into places to climb on.
//!
//! Run treats a window like a big picture frame. The parts of its edges that can be seen
//! are ledges and poles, and the inside is open air. Nothing here is made up.

use crate::world::{Post, STANDING_ROOM, World};
use eframe::egui::{Rect, Vec2, pos2, vec2};

/// Free space above and below every ledge, so that he never gets stuck under one.
const ROOM: f32 = STANDING_ROOM + 6.0;
const EDGE_THICKNESS: f32 = 4.0;
const SHORTEST_LEDGE: f32 = 70.0;
/// More would only keep the computer busy.
const MOST_THINGS: usize = 90;
const SHORTEST_POST: f32 = 130.0;

/// `windows` go from front to back, in Run's own units. `things` are the upper edges of
/// whatever his eyes have found: lines of text, buttons, icons. The Dock is as high as
/// `dock_height`, or 0.0 when it is hidden or at the side.
pub fn world_from(windows: &[Rect], things: &[Rect], dock_height: f32, size: Vec2) -> World {
    let mut in_order = vec![];
    if dock_height > 0.0 {
        in_order.push(find_dock(dock_height, size));
    }
    let solid = in_order.len();
    in_order.extend(windows);
    let (mut boxes, posts) = visible_edges(&in_order, solid, size);
    boxes.splice(0..0, in_order[..solid].iter().copied());
    add_things(&mut boxes, things, size);
    World::new(size, &boxes, &posts, false)
}

/// macOS tells how high the Dock is, but not how wide. It is always in the middle, and
/// nearly always at least this wide. The Dock is in front of him, so nobody can see him
/// climb up behind it.
fn find_dock(height: f32, size: Vec2) -> Rect {
    let width = (6.0 * height).min(size.x * 0.9);
    let corner = pos2((size.x - width) / 2.0, size.y - height);
    Rect::from_min_size(corner, vec2(width, height))
}

/// Turns things into thin ledges where there is still enough room for them. The lines of
/// text in between are only wallpaper to him.
fn add_things(ledges: &mut Vec<Rect>, things: &[Rect], size: Vec2) {
    let most = ledges.len() + MOST_THINGS;
    for thing in things {
        let y = thing.top();
        if y < STANDING_ROOM || y > size.y - ROOM || ledges.len() >= most {
            continue;
        }
        let too_close = ledges.iter().filter(|l| (l.top() - y).abs() < ROOM);
        let taken: Vec<_> = too_close
            .map(|l| (l.left() - 30.0, l.right() + 30.0))
            .collect();
        let whole = (thing.left().max(30.0), thing.right().min(size.x - 30.0));
        for (left, right) in free_parts(whole, &taken, SHORTEST_LEDGE) {
            let corners = [pos2(left, y), pos2(right, y + EDGE_THICKNESS)];
            ledges.push(Rect::from_points(&corners));
        }
    }
}

/// The first few areas are `solid` things in front of everything, and not windows.
fn visible_edges(windows: &[Rect], solid: usize, size: Vec2) -> (Vec<Rect>, Vec<Post>) {
    let mut ledges: Vec<Rect> = vec![];
    let mut posts: Vec<Post> = vec![];
    for (i, window) in windows.iter().enumerate().skip(solid) {
        let in_front = &windows[..i];

        for y in [window.top(), window.bottom()] {
            if y < STANDING_ROOM || y > size.y - ROOM {
                continue;
            }
            let covering = in_front.iter().filter(|w| w.top() < y && y < w.bottom());
            let mut taken: Vec<(f32, f32)> = covering.map(|w| (w.left(), w.right())).collect();
            let others = ledges.iter().chain(&windows[..solid]);
            let too_close = others.filter(|l| (l.top() - y).abs() < ROOM);
            taken.extend(too_close.map(|l| (l.left(), l.right())));
            let whole = (window.left().max(0.0), window.right().min(size.x));
            for (left, right) in free_parts(whole, &taken, SHORTEST_LEDGE) {
                let corners = [pos2(left, y), pos2(right, y + EDGE_THICKNESS)];
                ledges.push(Rect::from_points(&corners));
            }
        }

        for x in [window.left(), window.right()] {
            if x < 30.0 || x > size.x - 30.0 {
                continue;
            }
            let covering = in_front.iter().filter(|w| w.left() < x && x < w.right());
            let mut taken: Vec<(f32, f32)> = covering.map(|w| (w.top(), w.bottom())).collect();
            let too_close = posts.iter().filter(|post| (post.x - x).abs() < 30.0);
            taken.extend(too_close.map(|post| (post.top, post.bottom)));
            let whole = (window.top().max(0.0), window.bottom().min(size.y));
            for (top, bottom) in free_parts(whole, &taken, SHORTEST_POST) {
                posts.push(Post { x, top, bottom });
            }
        }
    }
    (ledges, posts)
}

/// What is left of a line when some parts of it are taken. Short bits are left out.
fn free_parts(whole: (f32, f32), taken: &[(f32, f32)], shortest: f32) -> Vec<(f32, f32)> {
    let mut taken = taken.to_vec();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut parts = vec![];
    let mut start = whole.0;
    for (from, to) in taken {
        parts.push((start, from.min(whole.1)));
        start = start.max(to);
    }
    parts.push((start, whole.1));
    parts.retain(|(start, end)| end - start >= shortest);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Action, Run};
    use eframe::egui::Pos2;

    const SIZE: Vec2 = vec2(3024.0, 1964.0);
    const DOCK: f32 = 128.0;

    fn window(left: f32, top: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(left, top) * 2.0, vec2(width, height) * 2.0)
    }

    #[test]
    fn hidden_edges_are_no_ledges() {
        let front = window(300.0, 200.0, 600.0, 400.0);
        let back = window(500.0, 300.0, 600.0, 400.0);
        let (ledges, posts) = visible_edges(&[front, back], 0, SIZE);
        // The top of the one at the back only starts where the front one ends.
        let top = ledges.iter().find(|l| l.top() == back.top()).unwrap();
        assert_eq!(top.left(), front.right());
        // Its left side shows only below the front window.
        let side = posts.iter().find(|p| p.x == back.left()).unwrap();
        assert_eq!(side.top, front.bottom());
    }

    /// Lives for a while on a screen, and returns the share of the tops that he saw.
    fn share_seen(name: &str, windows: &[Rect], dock: f32) -> f32 {
        let mut least = 1.0_f32;
        for seed in 0..3 {
            fastrand::seed(seed);
            let world = world_from(windows, &[], dock, SIZE);
            let mut run = Run::new(&world, 0.5);
            let mut visits = vec![0; world.perches.len()];
            let mut was_on = run.perch;
            let (mut climbing, mut resting) = (0, 0);
            const FRAMES: usize = 10 * 60 * 120;
            for _ in 0..FRAMES {
                run.update(1.0 / 120.0, &world);
                assert!(Rect::from_min_size(Pos2::ZERO, SIZE).contains(run.position));
                if run.perch != was_on {
                    was_on = run.perch;
                    visits[was_on] += 1;
                }
                match run.action {
                    Action::Climb { .. } => climbing += 1,
                    Action::Act(gesture, _) if gesture.is_restful() => resting += 1,
                    _ => {}
                }
            }
            let tops = world.boxes.len();
            let seen = visits[..tops].iter().filter(|count| **count > 0).count();
            println!(
                "{name}: {tops} tops, {} usable, visits {:?}, climbing {:.2}, resting {:.2}",
                world.destinations.len(),
                &visits[..tops],
                climbing as f32 / FRAMES as f32,
                resting as f32 / FRAMES as f32
            );
            least = least.min(seen as f32 / tops as f32);
        }
        least
    }

    #[test]
    fn he_gets_around_on_three_windows() {
        let windows = [
            window(116.0, 494.0, 580.0, 384.0),
            window(843.0, 478.0, 580.0, 385.0),
            window(473.0, 50.0, 580.0, 385.0),
        ];
        assert_eq!(share_seen("three", &windows, DOCK), 1.0);
        let with_wider_gaps = [
            window(420.0, 118.0, 587.0, 259.0),
            window(884.0, 596.0, 489.0, 231.0),
            window(116.0, 493.0, 580.0, 385.0),
        ];
        assert_eq!(share_seen("wider gaps", &with_wider_gaps, DOCK), 1.0);
    }

    /// A page full of text, with paragraphs of different lengths.
    #[test]
    fn he_climbs_on_text() {
        fastrand::seed(4);
        let line = |i: usize| {
            let left = 80.0 + (i * 53 % 7) as f32 * 180.0;
            let place = pos2(left, 90.0 + 24.0 * i as f32);
            Rect::from_min_size(place, vec2(300.0 + (i * 37 % 11) as f32 * 90.0, 8.0))
        };
        let things: Vec<Rect> = (0..75).map(line).collect();
        let started = std::time::Instant::now();
        let full = window(0.0, 33.0, 1512.0, 885.0);
        let world = world_from(&[full], &things, DOCK, SIZE);
        println!(
            "text: {} tops, {} usable, {} perches, built in {:?}",
            world.boxes.len(),
            world.destinations.len(),
            world.perches.len(),
            started.elapsed()
        );
        assert!(world.destinations.len() * 10 > world.boxes.len() * 8);
        let mut run = Run::new(&world, 0.5);
        for i in 0..20 * 60 * 120 {
            run.update(1.0 / 120.0, &world);
            // Every now and then all of the text disappears, and he must cope.
            if i % 9000 == 8999 {
                let empty = world_from(&[full], &[], DOCK, SIZE);
                run.move_to(&empty);
                for _ in 0..1200 {
                    run.update(1.0 / 120.0, &empty);
                    assert!(run.velocity.y < 480.0);
                }
                run.move_to(&world);
            }
            assert!(Rect::from_min_size(Pos2::ZERO, SIZE).contains(run.position));
        }
    }

    #[test]
    fn he_copes_with_any_screen() {
        let mess: Vec<Rect> = (0..14)
            .map(|i| {
                let i = i as f32;
                let (x, y) = ((i * 137.0) % 900.0, 60.0 + (i * 71.0) % 420.0);
                window(x, y, 380.0 + (i * 53.0) % 400.0, 250.0 + (i * 37.0) % 250.0)
            })
            .collect();
        share_seen("nothing", &[], 0.0);
        share_seen("only the dock", &[], DOCK);
        share_seen("full", &[window(0.0, 33.0, 1512.0, 885.0)], DOCK);
        share_seen("one", &[window(200.0, 90.0, 900.0, 780.0)], DOCK);
        share_seen(
            "side by side",
            &[
                window(0.0, 33.0, 756.0, 885.0),
                window(756.0, 33.0, 756.0, 885.0),
            ],
            DOCK,
        );
        share_seen("real full screen", &[window(0.0, 0.0, 1512.0, 982.0)], 0.0);
        share_seen("small", &[window(500.0, 300.0, 400.0, 300.0)], DOCK);
        assert!(share_seen("mess", &mess, DOCK) > 0.5);
    }
}
