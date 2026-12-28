//! Turns the open windows into places to climb on.
//!
//! Run treats a window like a big picture frame. The parts of its edges that can be seen
//! are ledges and poles, and the inside is open air. Where a screen has too little to
//! climb on, he makes up some small ledges of his own.

use crate::world::{Post, STANDING_ROOM, World, random_between};
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// How many ledges make a screen fun, with the edges of windows included.
const ENOUGH_LEDGES: usize = 46;
/// Free space above and below every ledge, so that he never gets stuck under one.
const ROOM: f32 = STANDING_ROOM + 10.0;
const EDGE_THICKNESS: f32 = 4.0;
const SHORTEST_LEDGE: f32 = 70.0;
const SHORTEST_POST: f32 = 130.0;

/// `windows` go from front to back, in Run's own units. `before` is the world as it was
/// until now. He remembers his own ledges in it, as long as no window is in their way.
pub fn world_from(windows: &[Rect], size: Vec2, before: Option<&World>) -> World {
    let (mut ledges, posts) = visible_edges(windows, size);
    let real = ledges.len();
    if let Some(before) = before {
        for ledge in &before.boxes[before.real_boxes..] {
            if fits(*ledge, &ledges, size) {
                ledges.push(*ledge);
            }
        }
    }
    make_up_ledges(&mut ledges, size);
    // The bottom of the screen and the edges of windows can be seen already.
    World::new(size, &ledges, &posts, 1 + real)
}

fn visible_edges(windows: &[Rect], size: Vec2) -> (Vec<Rect>, Vec<Post>) {
    let mut ledges: Vec<Rect> = vec![];
    let mut posts: Vec<Post> = vec![];
    for (i, window) in windows.iter().enumerate() {
        let in_front = &windows[..i];

        for y in [window.top(), window.bottom()] {
            if y < ROOM || y > size.y - ROOM {
                continue;
            }
            let covering = in_front.iter().filter(|w| w.top() < y && y < w.bottom());
            let mut taken: Vec<(f32, f32)> = covering.map(|w| (w.left(), w.right())).collect();
            let too_close = ledges.iter().filter(|l| (l.top() - y).abs() < ROOM);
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

/// Adds small ledges until there are enough. Each one is within reach of another, so
/// they grow over the screen like a plant, and never twice in the same way.
fn make_up_ledges(ledges: &mut Vec<Rect>, size: Vec2) {
    let floor = Rect::from_min_max(pos2(0.0, size.y), pos2(size.x, size.y + 5.0));
    for _ in 0..400 {
        let reachable = within_reach(ledges, floor);
        if reachable.len() > ENOUGH_LEDGES {
            break;
        }
        // Of a few ideas, the one furthest from everything else fills the biggest gap.
        let ideas = (0..60).filter_map(|_| imagine_ledge(ledges, &reachable, size));
        let gap = |idea: &Rect| {
            let distances = ledges.iter().map(|l| l.distance_to_pos(idea.center()));
            let gap = distances.fold(size.y - idea.center().y, f32::min);
            // He likes it up there.
            gap + 0.1 * (size.y - idea.center().y)
        };
        let best = ideas.max_by(|a, b| gap(a).total_cmp(&gap(b)));
        ledges.extend(best);
    }
}

/// The floor, and every ledge that is only a few easy moves away from it.
fn within_reach(ledges: &[Rect], floor: Rect) -> Vec<Rect> {
    let mut reachable = vec![floor];
    let mut rest = ledges.to_vec();
    let mut next = 0;
    while next < reachable.len() {
        let from = reachable[next];
        let is_near = |to: &Rect| {
            let across = (to.left() - from.right()).max(from.left() - to.right());
            across < 170.0 && (from.top() - to.top()).abs() < 112.0
        };
        reachable.extend(rest.iter().copied().filter(is_near));
        rest.retain(|to| !is_near(to));
        next += 1;
    }
    reachable
}

fn imagine_ledge(ledges: &[Rect], reachable: &[Rect], size: Vec2) -> Option<Rect> {
    let near = reachable[fastrand::usize(0..reachable.len())];
    let start: Pos2 = pos2(
        random_between(near.left(), near.right()),
        near.top() - random_between(50.0, 112.0),
    );
    let width = random_between(110.0, 230.0);
    let left = start.x + random_between(-1.0, 1.0) * 200.0 - width / 2.0;
    let idea = Rect::from_min_size(pos2(left, start.y), vec2(width, 28.0));

    fits(idea, ledges, size).then_some(idea)
}

/// Is this ledge on the screen, with enough room around it?
fn fits(idea: Rect, ledges: &[Rect], size: Vec2) -> bool {
    let on_screen = idea.left() > 30.0 && idea.right() < size.x - 30.0 && idea.top() > ROOM;
    let above_the_floor = idea.bottom() + ROOM < size.y;
    let has_room = ledges.iter().all(|other| {
        let beside = idea.left() - 34.0 > other.right() || idea.right() + 34.0 < other.left();
        let above = idea.bottom() + ROOM < other.top();
        let below = idea.top() - ROOM > other.bottom();
        beside || above || below
    });
    on_screen && above_the_floor && has_room
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Action, Run};

    const SIZE: Vec2 = vec2(3024.0, 1770.0);

    fn window(left: f32, top: f32, width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(left, top) * 2.0, vec2(width, height) * 2.0)
    }

    #[test]
    fn hidden_edges_are_no_ledges() {
        let front = window(300.0, 200.0, 600.0, 400.0);
        let back = window(500.0, 300.0, 600.0, 400.0);
        let (ledges, posts) = visible_edges(&[front, back], SIZE);
        // The top of the one at the back only starts where the front one ends.
        let top = ledges.iter().find(|l| l.top() == back.top()).unwrap();
        assert_eq!(top.left(), front.right());
        // Its left side shows only below the front window.
        let side = posts.iter().find(|p| p.x == back.left()).unwrap();
        assert_eq!(side.top, front.bottom());
    }

    #[test]
    fn he_remembers_his_own_ledges() {
        let before = world_from(&[window(80.0, 90.0, 700.0, 600.0)], SIZE, None);
        let after = world_from(&[window(120.0, 90.0, 700.0, 600.0)], SIZE, Some(&before));
        let own = &before.boxes[before.real_boxes..];
        let kept = own.iter().filter(|ledge| after.boxes.contains(ledge));
        assert!(kept.count() * 2 > own.len());
    }

    /// An empty screen, one window over everything, and a big mess.
    #[test]
    fn he_gets_around_on_any_screen() {
        let mess: Vec<Rect> = (0..14)
            .map(|i| {
                let i = i as f32;
                let (x, y) = ((i * 137.0) % 900.0, 30.0 + (i * 71.0) % 420.0);
                window(x, y, 380.0 + (i * 53.0) % 400.0, 250.0 + (i * 37.0) % 250.0)
            })
            .collect();
        let screens = [
            ("empty", vec![]),
            ("full", vec![window(0.0, 0.0, 1512.0, 885.0)]),
            (
                "two",
                vec![
                    window(80.0, 90.0, 700.0, 600.0),
                    window(620.0, 200.0, 800.0, 580.0),
                ],
            ),
            ("mess", mess),
        ];
        for (name, windows) in screens {
            for seed in 0..3 {
                fastrand::seed(seed);
                let started = std::time::Instant::now();
                let world = world_from(&windows, SIZE, None);
                let took = started.elapsed();
                let mut run = Run::new(&world, 0.5);
                let mut visited = vec![false; world.perches.len()];
                let (mut resting, mut highest) = (0, SIZE.y);
                for _ in 0..10 * 60 * 120 {
                    run.update(1.0 / 120.0, &world);
                    assert!(Rect::from_min_size(Pos2::ZERO, SIZE).contains(run.position));
                    visited[run.perch] = true;
                    highest = highest.min(run.position.y);
                    if matches!(run.action, Action::Act(gesture, _) if gesture.is_restful()) {
                        resting += 1;
                    }
                }
                let tops = world.perches.iter().filter(|perch| perch.is_top()).count();
                let seen = (0..visited.len()).filter(|p| visited[*p] && world.perches[*p].is_top());
                let seen = seen.count() as f32 / tops as f32;
                println!(
                    "{name}: {tops} tops, {} usable, saw {seen:.2}, highest {highest:.0}, resting {:.2}, built in {took:?}",
                    world.destinations.len(),
                    resting as f32 / 72_000.0
                );
                assert!(world.destinations.len() * 10 > tops * 7);
                assert!(seen > 0.5);
            }
        }
    }
}
