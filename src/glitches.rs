//! Looks for glitches: Run lives for hours on made-up screens, and nobody draws him. Every
//! test here stands for something that once looked wrong.

use crate::desktop::{self, Desktop};
use crate::eyes;
use crate::mind::{Gesture, Mind};
use crate::pose;
use crate::run::{Action, Run};
use crate::world::World;
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

const WIDTH: usize = 1512;
const HEIGHT: usize = 982;
const TOP_BAR: f32 = 33.0;
const DOCK_TOP: f32 = 918.0;
const FRAME: f32 = 1.0 / 120.0;

/// A dark app as large as the screen, with rows on the left, a page of text with boxes in
/// it, and a panel on the right. His eyes find all of it, like in a real app.
fn dark_app() -> Desktop {
    let mut dots = [38, 38, 38, 255].repeat(WIDTH * HEIGHT);
    let mut paint = |x: usize, y: usize, width: usize, height: usize, shade: u8| {
        for row in y..y + height {
            dots[(row * WIDTH + x) * 4..][..width * 4]
                .chunks_mut(4)
                .for_each(|dot| dot[..3].fill(shade));
        }
    };
    paint(0, 33, 290, 885, 31);
    paint(1150, 33, 1, 885, 52);
    for row in 0..14 {
        paint(24, 110 + row * 54, 90 + row * 37 % 130, 9, 170);
    }
    paint(10, 262, 270, 40, 48);
    for (row, y) in [120, 146, 172, 330, 356, 382, 408, 640, 666]
        .into_iter()
        .enumerate()
    {
        paint(380, y, 420 + row * 83 % 260, 9, 200);
    }
    paint(380, 215, 700, 80, 48);
    paint(380, 460, 330, 140, 90);
    paint(740, 460, 340, 140, 44);
    paint(350, 790, 760, 100, 48);
    paint(1060, 840, 34, 34, 190);
    for row in 0..4 {
        paint(1175, 90 + row * 190, 310, 130, 46);
        paint(1195, 120 + row * 190, 120 + row * 40, 9, 180);
    }

    // The world is measured in half points.
    let scaled = |rects: Vec<Rect>| {
        let scale = |rect: Rect| rect * 2.0;
        rects.into_iter().map(scale).collect()
    };
    let place = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_min_size(pos2(x, y), vec2(width, height)) * 2.0
    };
    // The bar and the Dock are not in the picture that he gets.
    dots[..33 * WIDTH * 4].fill(0);
    dots[DOCK_TOP as usize * WIDTH * 4..].fill(0);
    let sight = eyes::look_at(&dots, WIDTH);
    Desktop {
        size: vec2(WIDTH as f32, HEIGHT as f32) * 2.0,
        windows: vec![place(0.0, TOP_BAR, 1512.0, DOCK_TOP - TOP_BAR)],
        things: scaled(sight.things),
        sides: scaled(sight.sides),
        dock: Some(place(491.0, DOCK_TOP, 530.0, 64.0)),
        top_bar: TOP_BAR * 2.0,
    }
}

/// Lets him live several times for ten minutes, and shows `check` every moment of it.
fn watch(lives: u64, mut check: impl FnMut(u64, &Run, &World)) {
    let app = dark_app();
    for seed in 0..lives {
        fastrand::seed(seed);
        let world = desktop::world_from(&app);
        let mut run = Run::new(&world, [0.5, 0.2, 1.0][seed as usize % 3]);
        for _ in 0..10 * 60 * 120 {
            run.update(FRAME, &world);
            check(seed, &run, &world);
        }
    }
}

/// All the points that make up his body.
fn joints(run: &Run) -> Vec<Pos2> {
    let body = run.skeleton();
    let limbs = [body.near_leg, body.far_leg, body.near_arm, body.far_arm];
    [limbs.as_flattened(), &[body.head, body.neck]].concat()
}

/// He used to run around an app instead of through it.
#[test]
fn he_goes_through_a_dark_app() {
    let (mut inside, mut frames) = (0, 0);
    let mut seen = vec![];
    let mut places = 0;
    watch(3, |_, run, world| {
        frames += 1;
        inside += (run.position.y > 150.0 && run.position.y < DOCK_TOP * 2.0 - 6.0) as i32;
        places = world.destinations.len();
        if world.destinations.contains(&run.perch) && !seen.contains(&run.perch) {
            seen.push(run.perch);
        }
    });
    let share = inside as f32 / frames as f32;
    println!(
        "inside {share:.2} of the time, on {} of {places}",
        seen.len()
    );
    assert!(share > 0.6, "he is inside only {share} of the time");
    assert!(places > 20, "he sees only {places} places");
    assert!(seen.len() as f32 > 0.8 * places as f32);
}

/// Arms spun around, knees flipped over, and he hopped when he got up from an edge.
#[test]
fn nothing_jerks() {
    let mut before: Option<(u64, Vec<Pos2>)> = None;
    let mut worst = 0.0_f32;
    watch(12, |seed, run, _| {
        let now = joints(run);
        if let Some((life, old)) = &before
            && *life == seed
        {
            let steps = now.iter().zip(old).map(|(new, old)| new.distance(*old));
            let step = steps.fold(0.0, f32::max);
            worst = worst.max(step);
            // Hands get fast in a cartwheel and in a landing, but not in anything calm.
            let is_calm = matches!(
                run.action,
                Action::Act(..)
                    | Action::Move { .. }
                    | Action::Stand { .. }
                    | Action::WindUp { .. }
            );
            let limit = if is_calm { 12.5 } else { 18.0 };
            assert!(
                step < limit,
                "life {seed}: {step} in one frame, {} into what he does",
                run.action_time
            );
        }
        before = Some((seed, now));
    });
    println!("the fastest step is {worst:.1}");
}

/// A hand that moves past straight up must not take the arm around the other way.
#[test]
fn an_arm_can_point_straight_up() {
    let [left, right] = [-1.0, 1.0].map(|x| pose::arm_from_shoulder(vec2(x, 20.0)));
    assert!((left.shoulder - right.shoulder).abs() < 0.2);
}

/// After he had lowered himself over an edge, he climbed on without touching the wall.
#[test]
fn he_holds_on_when_he_climbs() {
    let mut without = 0;
    watch(6, |seed, run, _| {
        let climbs = matches!(run.action, Action::Climb { .. }) && run.rope.is_none();
        let body = run.skeleton();
        let wall = run.position.x + run.facing * 13.0;
        let gap = |hand: Pos2| (hand.x - wall).abs();
        let nearest = gap(body.near_arm[2]).min(gap(body.far_arm[2]));
        without = if climbs && run.action_time > 0.35 && nearest > 4.0 {
            without + 1
        } else {
            0
        };
        assert!(without < 40, "life {seed}: his hands are {nearest} away");
    });
}

/// His steps didn't match his speed, and his feet moved while he looked around.
#[test]
fn his_feet_stay_where_he_puts_them() {
    // For walking and for looking around: how fast the foot that stands moves.
    let mut slides = [(0.0, 0); 2];
    let mut planted = [None; 2];
    watch(6, |_, run, _| {
        let kind = match run.action {
            Action::Move { speed, .. } if speed < 110.0 && run.low == 0.0 => 0,
            Action::Act(Gesture::LookAround, _) if run.action_time > 0.5 => 1,
            _ => {
                planted = [None; 2];
                return;
            }
        };
        let body = run.skeleton();
        let mut slowest: Option<f32> = None;
        for (foot, old) in [body.near_leg[2], body.far_leg[2]].iter().zip(&mut planted) {
            let is_down = run.position.y - foot.y < 0.6;
            if let (true, Some(old)) = (is_down, *old) {
                let speed: Vec2 = (*foot - old) / FRAME;
                slowest = Some(slowest.unwrap_or(f32::MAX).min(speed.x.abs()));
            }
            *old = is_down.then_some(*foot);
        }
        if let Some(speed) = slowest {
            slides[kind].0 += speed.min(300.0);
            slides[kind].1 += 1;
        }
    });
    let [walk, look] = slides.map(|(sum, count)| sum / count as f32);
    println!("a foot slides at {walk:.1} when he walks and {look:.1} when he looks around");
    assert!(walk < 20.0 && look < 8.0);
}

/// He once walked on the spot at the end of a ledge, on his way to a place that he had no
/// way to. Without a way, he has to stay on the ground that he is on.
#[test]
fn he_only_goes_where_he_can_get() {
    fastrand::seed(1);
    let mut world = desktop::world_from(&dark_app());
    for links in &mut world.links {
        links.clear();
    }
    for here in world.destinations.clone() {
        let place = world.perches[here].first;
        let mut mind = Mind::new(&world, here, place, 0.5);
        mind.destination.perch = here + 1;
        mind.choose_destination(&world, here, place);
        assert_eq!(mind.destination.perch, here);
    }
}

/// The same, for whatever else could stop him.
#[test]
fn he_never_gets_stuck() {
    let mut old = Pos2::ZERO;
    let mut still = 0;
    watch(36, |seed, run, _| {
        let moves = matches!(
            run.action,
            Action::Move { .. } | Action::Climb { .. } | Action::Cross { .. }
        );
        still = if moves && run.position.distance(old) < 0.02 {
            still + 1
        } else {
            0
        };
        old = run.position;
        assert!(still < 150, "life {seed}: stuck at {}", run.position);
    });
}
