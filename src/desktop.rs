//! Turns the open windows into places to climb on.
//!
//! Run treats a window like a big picture frame. The parts of its edges that can be seen
//! are ledges and poles. When he may look, the boxes, lines and text inside are an
//! obstacle course, and otherwise the inside is open air. Nothing here is made up.

use crate::world::{Post, STANDING_ROOM, World};
use eframe::egui::{Rect, Vec2, pos2};

/// Free space above and below every ledge, so that he never gets stuck under one.
const ROOM: f32 = STANDING_ROOM + 6.0;
/// He is wider than his feet.
const SHOULDER: f32 = 14.0;
/// At the sides of the screen there must be room for his arms too.
const SIDE: f32 = 32.0;
const EDGE_THICKNESS: f32 = 4.0;
const SHORTEST_LEDGE: f32 = 70.0;
/// More would only keep the computer busy.
const MOST_THINGS: usize = 90;
const SHORTEST_POST: f32 = 130.0;
const MOST_SIDES: usize = 20;
const ROUNDEST_CORNER: f32 = 44.0;

/// What the screen looks like, in Run's own units.
#[derive(Clone, Default, PartialEq)]
pub struct Desktop {
    pub size: Vec2,
    /// From front to back.
    pub windows: Vec<Rect>,
    /// The upper edges of whatever his eyes have found: lines of text, buttons, icons.
    pub things: Vec<Rect>,
    /// Upright lines that his eyes have found: the sides of boxes, and lines between panels.
    pub sides: Vec<Rect>,
    /// Nothing at all when it is hidden or at the side.
    pub dock: Option<Rect>,
    /// How high the bar at the top is. It is solid, and so is the Dock.
    pub top_bar: f32,
}

pub fn world_from(desktop: &Desktop) -> World {
    let size = desktop.size;
    let mut solid = floor_around(desktop.dock, size);
    solid.extend(desktop.dock);
    if desktop.top_bar > 0.0 {
        // With a little air, so that his hair stays clear of it.
        let corner = pos2(size.x, desktop.top_bar + 6.0);
        solid.push(Rect::from_min_max(pos2(0.0, -5.0), corner));
    }
    let in_order = [&solid[..], &desktop.windows].concat();
    let (edges, mut posts) = visible_edges(&in_order, solid.len(), size);
    let mut boxes = [solid, edges].concat();
    let (mut things, mut sides) = (desktop.things.clone(), desktop.sides.clone());
    square_corners(&mut things, &mut sides);
    add_things(&mut boxes, &things, size);
    add_sides(&mut posts, &sides, lowest_ceiling(&boxes), size);
    World::new(size, &boxes, &posts, false)
}

/// The floor is a little above the end of the screen, so that all of him can be seen. It
/// stops at both sides of the Dock, with room for his shoulders.
fn floor_around(dock: Option<Rect>, size: Vec2) -> Vec<Rect> {
    let part =
        |left: f32, right: f32| Rect::from_min_max(pos2(left, size.y - 10.0), pos2(right, size.y));
    match dock {
        Some(dock) => {
            let left = part(SIDE, dock.left() - SHOULDER);
            let right = part(dock.right() + SHOULDER, size.x - SIDE);
            let mut parts = vec![left, right];
            parts.retain(|part| part.width() > 100.0);
            if parts.is_empty() { vec![dock] } else { parts }
        }
        None => vec![part(SIDE, size.x - SIDE)],
    }
}

/// Turns things into thin ledges where there is still enough room for them. The lines of
/// text in between are only wallpaper to him.
fn add_things(ledges: &mut Vec<Rect>, things: &[Rect], size: Vec2) {
    let highest = lowest_ceiling(ledges);
    let most = ledges.len() + MOST_THINGS;
    for thing in things {
        let y = thing.top();
        if y < highest || y > size.y - ROOM || ledges.len() >= most {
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

/// A box with round corners has a gap between its top and its sides. Close it, so that he
/// can climb from one to the other.
fn square_corners(things: &mut [Rect], sides: &mut [Rect]) {
    for side in sides {
        let x = side.left();
        // Straight lines have no height, and text has.
        for thing in things.iter_mut().filter(|thing| thing.height() == 0.0) {
            let y = thing.top();
            let gap = (thing.left() - x).max(x - thing.right());
            if !(0.0..ROUNDEST_CORNER).contains(&gap) {
                continue;
            }
            if (side.top() - y).abs() < ROUNDEST_CORNER {
                side.min.y = y;
            } else if (side.bottom() - y).abs() < ROUNDEST_CORNER {
                side.max.y = y;
            } else {
                continue;
            }
            thing.min.x = thing.min.x.min(x);
            thing.max.x = thing.max.x.max(x);
        }
    }
}

/// Turns upright lines into poles, unless there is one already.
fn add_sides(posts: &mut Vec<Post>, sides: &[Rect], highest: f32, size: Vec2) {
    let most = posts.len() + MOST_SIDES;
    for side in sides {
        let x = side.left();
        if x < 30.0 || x > size.x - 30.0 || posts.len() >= most {
            continue;
        }
        let too_close = posts.iter().filter(|post| (post.x - x).abs() < 30.0);
        let taken: Vec<_> = too_close.map(|post| (post.top, post.bottom)).collect();
        let whole = (side.top().max(highest - STANDING_ROOM), side.bottom());
        for (top, bottom) in free_parts(whole, &taken, SHORTEST_POST) {
            posts.push(Post { x, top, bottom });
        }
    }
}

/// Under the top bar there must be enough room to stand.
fn lowest_ceiling(boxes: &[Rect]) -> f32 {
    let bar = boxes.iter().find(|b| b.top() < 0.0);
    bar.map_or(0.0, |bar| bar.bottom()) + STANDING_ROOM + 4.0
}

/// The first few areas are `solid` things in front of everything, and not windows.
fn visible_edges(windows: &[Rect], solid: usize, size: Vec2) -> (Vec<Rect>, Vec<Post>) {
    let highest = lowest_ceiling(&windows[..solid]);
    let mut ledges: Vec<Rect> = vec![];
    let mut posts: Vec<Post> = vec![];
    for (i, window) in windows.iter().enumerate().skip(solid) {
        let in_front = &windows[..i];

        for y in [window.top(), window.bottom()] {
            if y < highest || y > size.y - ROOM {
                continue;
            }
            let covering = in_front.iter().filter(|w| w.top() < y && y < w.bottom());
            let mut taken: Vec<(f32, f32)> = covering.map(|w| (w.left(), w.right())).collect();
            let others = ledges.iter().chain(&windows[..solid]);
            let too_close = others.filter(|l| (l.top() - y).abs() < ROOM);
            taken.extend(too_close.map(|l| (l.left(), l.right())));
            let whole = (window.left().max(SIDE), window.right().min(size.x - SIDE));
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
            let whole = (
                window.top().max(highest - STANDING_ROOM),
                window.bottom().min(size.y),
            );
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
    use crate::world::World;
    use eframe::egui::vec2;

    const SIZE: Vec2 = vec2(3024.0, 1964.0);
    const TOP_BAR: f32 = 66.0;

    fn window(left: f32, top: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(left, top) * 2.0, vec2(width, height) * 2.0)
    }

    fn desktop(windows: &[Rect]) -> Desktop {
        Desktop {
            size: SIZE,
            windows: windows.to_vec(),
            things: vec![],
            sides: vec![],
            dock: Some(window(490.0, 918.0, 532.0, 64.0)),
            top_bar: TOP_BAR,
        }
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

    /// Whatever he does, all of him stays on the visible part of the screen.
    fn check_visible(run: &Run, desktop: &Desktop) {
        let body = run.skeleton();
        assert!(run.mind.flag.y > desktop.top_bar + 60.0 && run.mind.flag.y < SIZE.y - 4.0);
        let limbs = [body.near_leg, body.far_leg, body.near_arm, body.far_arm];
        let crown = body.head - vec2(0.0, 9.0);
        for point in limbs.as_flattened().iter().chain([&body.head, &crown]) {
            let seen = point.y > desktop.top_bar && point.y < desktop.size.y - 4.0;
            let beside = point.x > 0.0 && point.x < desktop.size.x;
            assert!(seen && beside, "{point} is off the screen");
            if let Some(dock) = desktop.dock {
                assert!(!dock.contains(run.mind.flag - vec2(0.0, 1.0)));
                // Hands and feet may touch its front.
                assert!(
                    !dock.shrink(13.0).contains(*point),
                    "{point} is in the Dock"
                );
            }
        }
        if let Some(dock) = desktop.dock {
            let middle = [body.head, body.neck, body.hip];
            // He may lean over its corner a little when he pulls himself up.
            let inside = dock.shrink(4.0);
            assert!(!middle.iter().any(|point| inside.contains(*point)));
        }
    }

    /// Lives for half an hour. Returns the share of the tops that he saw, and the share
    /// of his time in the busiest quarter of the screen height.
    fn live(name: &str, desktop: &Desktop) -> (f32, f32) {
        let (mut least, mut most) = (1.0_f32, 0.0_f32);
        for seed in 0..3 {
            fastrand::seed(seed);
            let world = world_from(desktop);
            let mut run = Run::new(&world, 0.5);
            let mut time_on = vec![0; world.perches.len()];
            let mut heights = [0; 4];
            let (mut flags, mut flag, mut ropes, mut was_rope) = ([0; 4], run.mind.flag, 0, false);
            const FRAMES: usize = 30 * 60 * 120;
            for _ in 0..FRAMES {
                run.update(1.0 / 120.0, &world);
                check_visible(&run, desktop);
                time_on[run.perch] += 1;
                let quarter = |y: f32| ((y / SIZE.y * 4.0) as usize).min(3);
                heights[quarter(run.position.y)] += 1;
                if run.mind.flag != flag {
                    flag = run.mind.flag;
                    flags[quarter(flag.y)] += 1;
                }
                let is_rope = matches!(
                    run.action,
                    Action::ThrowRope { .. } | Action::FlyToRope { .. }
                );
                ropes += (is_rope && !was_rope) as i32;
                was_rope = is_rope;
            }
            let tops: Vec<usize> = world.destinations.clone();
            let seen = tops.iter().filter(|top| time_on[**top] > 0).count();
            let shares = heights.map(|count| count as f32 / FRAMES as f32);
            println!(
                "{name}: {} boxes, {} usable, {seen} seen, time from top to bottom {shares:.2?}, flags {flags:?}, ropes {ropes}",
                world.boxes.len(),
                tops.len(),
            );
            least = least.min(seen as f32 / tops.len() as f32);
            most = most.max(shares.into_iter().fold(0.0, f32::max));
        }
        (least, most)
    }

    #[test]
    fn he_gets_all_over_three_windows() {
        let close = desktop(&[
            window(116.0, 494.0, 580.0, 384.0),
            window(843.0, 478.0, 580.0, 385.0),
            window(473.0, 50.0, 580.0, 385.0),
        ]);
        let wide_gaps = desktop(&[
            window(420.0, 118.0, 586.0, 259.0),
            window(884.0, 596.0, 488.0, 231.0),
            window(116.0, 494.0, 580.0, 384.0),
        ]);
        // Without any windows the top bar is all there is, and he has to find his way up.
        for (name, desktop, limit) in [
            ("close", close, 0.65),
            ("wide gaps", wide_gaps, 0.65),
            // Here he plays at the bottom, and climbs all the way up as a treat.
            ("nothing", desktop(&[]), 0.93),
        ] {
            let (seen, busiest) = live(name, &desktop);
            assert_eq!(seen, 1.0);
            assert!(
                busiest < limit,
                "he spends {busiest} of his time at one height"
            );
        }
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
        let empty = desktop(&[window(0.0, 33.0, 1512.0, 885.0)]);
        let full = Desktop {
            things: (0..75).map(line).collect(),
            ..empty.clone()
        };
        let (seen, busiest) = live("text", &full);
        assert!(seen > 0.8 && busiest < 0.6);

        // Every now and then all of the text disappears, and he must cope.
        let worlds: [(World, &Desktop); 2] =
            [(world_from(&full), &full), (world_from(&empty), &empty)];
        let mut run = Run::new(&worlds[1].0, 0.5);
        for i in 0..200 {
            let (before, _) = &worlds[(i + 1) % 2];
            let (world, desktop) = &worlds[i % 2];
            run.move_to(before, world);
            for _ in 0..fastrand::usize(200..3000) {
                run.update(1.0 / 120.0, world);
                check_visible(&run, desktop);
                assert!(run.velocity.y < 480.0);
            }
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
        let whole = window(0.0, 0.0, 1512.0, 982.0);
        let no_dock = Desktop {
            dock: None,
            ..desktop(&[whole])
        };
        let full_screen = Desktop {
            top_bar: 0.0,
            ..no_dock.clone()
        };
        let halves = [
            window(0.0, 33.0, 756.0, 885.0),
            window(756.0, 33.0, 756.0, 885.0),
        ];
        live("no windows", &desktop(&[]));
        live("no dock", &no_dock);
        live("full screen", &full_screen);
        live("full", &desktop(&[window(0.0, 33.0, 1512.0, 885.0)]));
        live("side by side", &desktop(&halves));
        live("one", &desktop(&[window(200.0, 90.0, 900.0, 780.0)]));
        live("small", &desktop(&[window(500.0, 300.0, 400.0, 300.0)]));
        let (seen, _) = live("mess", &desktop(&mess));
        assert!(seen > 0.8);
    }

    /// Something small changes far away from him. That is no reason to change his mind.
    #[test]
    fn he_keeps_his_goal() {
        fastrand::seed(6);
        let screen = |shift: f32| {
            world_from(&desktop(&[
                window(116.0, 494.0, 580.0, 384.0),
                window(843.0 + shift, 478.0, 580.0, 385.0),
            ]))
        };
        let mut world = screen(0.0);
        let mut run = Run::new(&world, 0.5);
        let mut lost = 0;
        for i in 0..200 {
            for _ in 0..fastrand::usize(300..1200) {
                run.update(1.0 / 120.0, &world);
            }
            while !run.is_on_his_feet() {
                run.update(1.0 / 120.0, &world);
            }
            let flag = run.mind.flag;
            let next = screen((i % 5) as f32);
            run.move_to(&world, &next);
            world = next;
            lost += i32::from(run.mind.flag.distance(flag) > 1.0);
        }
        assert!(lost < 5, "he lost his goal {lost} times");
    }
}
