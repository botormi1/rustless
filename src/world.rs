//! The world: solid boxes, the places where Run can be, and the ways between them.
//!
//! Distances are measured in Run's own units. He is about 67 units tall, so for a
//! person of 1.75 metres, one metre is about 38 units. The limits below follow from
//! what very skilled people can do.

use crate::rope::{GRIP_HEIGHT, Swing};
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

/// How fast things fall, in units per second, per second.
pub const GRAVITY: f32 = 700.0;

/// How far from a wall the middle of his body stays while he hangs on it.
pub const WALL_GAP: f32 = 13.0;
/// How high above his feet his hands are when he hangs from an edge.
pub const HAND_HEIGHT: f32 = 62.0;
/// Where he can stand upright, and where he can still crawl.
pub const STANDING_ROOM: f32 = 72.0;
pub const CRAWLING_ROOM: f32 = 34.0;

const BODY_HEIGHT: f32 = 66.0;
/// Jumping up onto something, and jumping up to grab something.
const HIGHEST_JUMP: f32 = 45.0;
const HIGHEST_GRAB: f32 = 52.0;
/// About three metres. Anything deeper needs a wall or a rope.
const DEEPEST_DROP: f32 = 115.0;
const DEEPEST_DROP_FROM_WALL: f32 = 80.0;
/// About eight metres of rope, from his hand to the hook.
const ROPE_LENGTH: f32 = 300.0;
const FASTEST_JUMP: f32 = 330.0;
const FASTEST_WALL_JUMP: f32 = 250.0;

/// Somewhere he can be: on top of a box, or hanging on a wall.
pub struct Perch {
    pub surface: Surface,
    /// The two ends, as places for his feet. On top of a box from left to right, and
    /// on a wall from high to low.
    pub first: Pos2,
    pub last: Pos2,
    /// The box it belongs to. The sides of the screen and pipes have none.
    pub on_box: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Top,
    /// The wall is to his right (1.0) or to his left (-1.0).
    Wall(f32),
}

impl Perch {
    pub fn is_top(&self) -> bool {
        self.surface == Surface::Top
    }

    fn has(&self, place: Pos2) -> bool {
        place.x >= self.first.x - 0.1
            && place.x <= self.last.x + 0.1
            && place.y >= self.first.y - 0.1
            && place.y <= self.last.y + 0.1
    }

    fn random_place(&self) -> Pos2 {
        self.first + (self.last - self.first) * fastrand::f32()
    }

    /// A place on a wall, close to a certain height.
    fn place_near(&self, y: f32) -> Pos2 {
        pos2(self.first.x, y.clamp(self.first.y, self.last.y))
    }
}

/// A way from one perch to another.
#[derive(Clone, Copy)]
pub struct Link {
    pub to: usize,
    pub leave: Pos2,
    pub arrive: Pos2,
    pub way: Way,
}

#[derive(Clone, Copy)]
pub enum Way {
    Jump,
    /// Let go of a wall and drop.
    LetGo,
    PullUp,
    /// Turn around at the edge and hang from it by the hands.
    LowerDown,
    Swing(Swing),
    /// Shoot a hook at an edge and be hauled up towards it.
    Haul {
        hook: Pos2,
    },
    /// Slide down a rope.
    Rappel {
        hook: Pos2,
    },
}

pub struct World {
    pub size: Vec2,
    /// Box 0 is the floor. In screen coordinates, a bigger `y` is lower down.
    pub boxes: Vec<Rect>,
    /// Tall thin lines that he can climb like a drainpipe. They don't block his way.
    pub pipes: Vec<f32>,
    pub perches: Vec<Perch>,
    /// For every perch, the ways that lead away from it.
    pub links: Vec<Vec<Link>>,
    /// The tops that he can get to from the floor, and also get back from.
    pub destinations: Vec<usize>,
}

/// The things on a busy screen with a chat window, as left, top, right, bottom.
/// One day this list comes from the real screen.
const BUSY_SCREEN: [[f32; 4]; 53] = [
    // A side bar.
    [18.0, 56.0, 73.0, 73.0],
    [18.0, 91.0, 90.0, 107.0],
    [18.0, 124.0, 144.0, 142.0],
    [18.0, 159.0, 118.0, 175.0],
    [18.0, 193.0, 112.0, 210.0],
    [18.0, 227.0, 139.0, 244.0],
    [18.0, 261.0, 91.0, 278.0],
    [18.0, 295.0, 77.0, 312.0],
    [18.0, 348.0, 75.0, 362.0],
    [8.0, 380.0, 271.0, 401.0],
    [18.0, 420.0, 77.0, 431.0],
    [18.0, 449.0, 102.0, 465.0],
    [18.0, 502.0, 95.0, 516.0],
    [18.0, 539.0, 76.0, 552.0],
    [18.0, 572.0, 183.0, 587.0],
    [18.0, 606.0, 136.0, 621.0],
    [18.0, 658.0, 86.0, 672.0],
    [16.0, 843.0, 87.0, 864.0],
    // A conversation.
    [671.0, 55.0, 857.0, 96.0],
    [346.0, 133.0, 569.0, 147.0],
    [328.0, 165.0, 820.0, 199.0],
    [346.0, 221.0, 422.0, 235.0],
    [328.0, 254.0, 643.0, 266.0],
    [365.0, 314.0, 825.0, 396.0],
    [365.0, 423.0, 825.0, 494.0],
    [365.0, 515.0, 831.0, 569.0],
    [328.0, 624.0, 448.0, 742.0],
    [313.0, 800.0, 871.0, 845.0],
    // A second panel.
    [1014.0, 90.0, 1477.0, 366.0],
    [932.0, 401.0, 1438.0, 438.0],
    [932.0, 469.0, 1477.0, 664.0],
    [963.0, 695.0, 1128.0, 711.0],
    [917.0, 800.0, 1492.0, 845.0],
    // Small things in the emptier corners, so that there is always a next hold.
    [200.0, 475.0, 266.0, 490.0],
    [130.0, 530.0, 200.0, 545.0],
    [204.0, 640.0, 270.0, 655.0],
    [110.0, 700.0, 200.0, 715.0],
    [190.0, 755.0, 268.0, 770.0],
    [110.0, 815.0, 190.0, 830.0],
    [440.0, 60.0, 580.0, 76.0],
    [470.0, 630.0, 600.0, 646.0],
    [560.0, 700.0, 700.0, 716.0],
    [720.0, 640.0, 850.0, 656.0],
    [470.0, 752.0, 550.0, 768.0],
    [760.0, 740.0, 860.0, 756.0],
    [1190.0, 725.0, 1300.0, 741.0],
    [1350.0, 695.0, 1450.0, 711.0],
    [960.0, 745.0, 1070.0, 761.0],
    [848.0, 590.0, 882.0, 606.0],
    [848.0, 480.0, 882.0, 496.0],
    [848.0, 370.0, 882.0, 386.0],
    [848.0, 260.0, 882.0, 276.0],
    [848.0, 150.0, 882.0, 166.0],
];
/// The lines between the panels of that window, from top to bottom.
const BUSY_SCREEN_LINES: [f32; 2] = [287.5, 897.0];
const BUSY_SCREEN_SIZE: Vec2 = vec2(1512.0, 885.0);

impl World {
    pub fn busy_screen(size: Vec2) -> Self {
        let scale = size / BUSY_SCREEN_SIZE;
        let place = |x: f32, y: f32| pos2(x * scale.x, y * scale.y);
        let boxes = BUSY_SCREEN.map(|[left, top, right, bottom]| {
            Rect::from_min_max(place(left, top), place(right, bottom))
        });
        let pipes = BUSY_SCREEN_LINES.map(|x| x * scale.x);
        Self::new(size, &boxes, &pipes)
    }

    pub fn new(size: Vec2, boxes: &[Rect], pipes: &[f32]) -> Self {
        let floor = Rect::from_min_max(pos2(0.0, size.y - 5.0), size.to_pos2());
        let mut world = Self {
            size,
            boxes: [&[floor], boxes].concat(),
            pipes: pipes.to_vec(),
            perches: vec![],
            links: vec![],
            destinations: vec![],
        };
        world.find_perches();
        world.find_links();
        world.find_destinations();
        world
    }

    fn find_perches(&mut self) {
        for (number, b) in self.boxes.iter().enumerate() {
            // Perch 0 is the floor, because the floor is box 0.
            self.perches.push(Perch {
                surface: Surface::Top,
                first: pos2(b.left() + 4.0, b.top()),
                last: pos2(b.right() - 4.0, b.top()),
                on_box: Some(number),
            });
        }
        for number in 1..self.boxes.len() {
            let b = self.boxes[number];
            for (facing, x) in [(1.0, b.left()), (-1.0, b.right())] {
                self.add_wall(
                    facing,
                    x,
                    b.top(),
                    b.bottom() + HAND_HEIGHT - 8.0,
                    Some(number),
                );
            }
        }
        let mut sides = vec![(1.0, self.size.x), (-1.0, 0.0)];
        for x in &self.pipes {
            sides.extend([(1.0, *x), (-1.0, *x)]);
        }
        for (facing, x) in sides {
            self.add_wall(facing, x, 40.0, self.size.y, None);
        }
    }

    /// Adds a wall if there is room beside it. A box underneath cuts it short.
    fn add_wall(&mut self, facing: f32, wall_x: f32, top: f32, lowest: f32, on_box: Option<usize>) {
        let x = wall_x - facing * WALL_GAP;
        let mut lowest = lowest.max(top + HAND_HEIGHT);
        for b in &self.boxes {
            let beside = b.left() < x + WALL_GAP - 1.0 && b.right() > x - WALL_GAP + 1.0;
            if beside && b.bottom() > top - 30.0 {
                lowest = lowest.min(b.top() - 4.0);
            }
        }
        // If the ground is close he can't hang at full length, but a chest-high edge
        // is still easy to climb.
        let highest = lowest.min(top + HAND_HEIGHT);
        if highest >= top + 40.0 && x > 10.0 && x < self.size.x - 10.0 {
            self.perches.push(Perch {
                surface: Surface::Wall(facing),
                first: pos2(x, highest),
                last: pos2(x, lowest),
                on_box,
            });
        }
    }

    fn find_links(&mut self) {
        let count = self.perches.len();
        self.links = (0..count)
            .map(|from| {
                let others = (0..count).filter(|to| *to != from);
                others.flat_map(|to| self.ways_between(from, to)).collect()
            })
            .collect();
    }

    /// Imagines different ways across and keeps a few that work.
    fn ways_between(&self, from: usize, to: usize) -> Vec<Link> {
        let (start, goal) = (&self.perches[from], &self.perches[to]);
        let several = |tries: usize, imagine: &dyn Fn() -> Option<Link>| -> Vec<Link> {
            (0..tries).filter_map(|_| imagine()).take(3).collect()
        };

        if start.on_box.is_some() && start.on_box == goal.on_box {
            return self.over_own_edge(start, goal, to).into_iter().collect();
        }
        let mut ways = several(60, &|| self.imagine_jump(start, goal, to));
        ways.extend(self.straight_down(start, goal, to));
        if ways.is_empty() && start.is_top() {
            ways = match goal.surface {
                Surface::Top => several(1500, &|| self.imagine_swing(start, goal, to)),
                Surface::Wall(_) => several(12, &|| self.imagine_haul(start, goal, to)),
            };
        }
        ways
    }

    /// Between the top of a box and its own sides.
    fn over_own_edge(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let top = if start.is_top() {
            start.first.y
        } else {
            goal.first.y
        };
        let inside = |wall: &Perch, facing: f32| {
            let inwards = facing * (WALL_GAP + 12.0);
            pos2(wall.first.x + inwards, top)
        };
        let (leave, arrive, way) = match (start.surface, goal.surface) {
            (Surface::Wall(facing), Surface::Top) => {
                (start.first, inside(start, facing), Way::PullUp)
            }
            (Surface::Top, Surface::Wall(facing)) => {
                (inside(goal, facing), goal.first, Way::LowerDown)
            }
            _ => return None,
        };
        Some(Link {
            to,
            leave,
            arrive,
            way,
        })
    }

    fn imagine_jump(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let (leave, arrive) = match (start.surface, goal.surface) {
            (Surface::Top, Surface::Top) => {
                let direction = random_direction();
                if goal.first.y < start.first.y {
                    // Going up: stand clear of the goal's edge, land a little way in.
                    let edge = near_end(goal, direction);
                    let run_up = random_between(20.0, 120.0);
                    let landing = random_between(8.0, 50.0);
                    (
                        edge - direction * vec2(run_up, 0.0),
                        edge + direction * vec2(landing, 0.0),
                    )
                } else {
                    // Going down or across: leave from the very edge.
                    let edge = near_end(start, -direction);
                    let reach = random_between(25.0, 230.0);
                    (edge, edge + direction * vec2(reach, 0.0))
                }
            }
            (Surface::Top, Surface::Wall(facing)) => {
                let arrive = goal.place_near(start.first.y - random_between(-30.0, 52.0));
                (
                    arrive - facing * vec2(random_between(0.0, 130.0), 0.0),
                    arrive,
                )
            }
            // Off a wall he can only leap backwards, away from it.
            (Surface::Wall(facing), Surface::Top) => {
                let edge = near_end(goal, -facing);
                let landing = random_between(8.0, 50.0);
                let leave = start.place_near(goal.first.y + random_between(-80.0, 12.0));
                (leave, edge - facing * vec2(landing, 0.0))
            }
            (Surface::Wall(facing), Surface::Wall(other)) => {
                if facing == other {
                    return None;
                }
                let arrive = goal.random_place();
                (
                    start.place_near(arrive.y + random_between(-50.0, 12.0)),
                    arrive,
                )
            }
        };
        // Tops are level, so the height always comes from the perch itself.
        let leave = if start.is_top() {
            pos2(leave.x, start.first.y)
        } else {
            leave
        };
        let arrive = if goal.is_top() {
            pos2(arrive.x, goal.first.y)
        } else {
            arrive
        };

        let link = Link {
            to,
            leave,
            arrive,
            way: Way::Jump,
        };
        let possible = start.has(leave)
            && goal.has(arrive)
            && human_jump(start.surface, goal.surface, leave, arrive)
            && self.can_leap(leave, launch(leave, arrive));
        possible.then_some(link)
    }

    /// From a wall down to whatever is right below it.
    fn straight_down(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        if start.is_top() || !goal.is_top() {
            return None;
        }
        let arrive = pos2(start.last.x, goal.first.y);
        let drop = arrive.y - start.last.y;
        let column = Rect::from_min_max(start.last, arrive).expand2(vec2(WALL_GAP - 1.0, -1.0));
        if drop < 5.0 || !goal.has(arrive) || self.hits_a_box(column) {
            return None;
        }
        let way = if drop <= DEEPEST_DROP_FROM_WALL {
            Way::LetGo
        } else {
            let hook = self.hook_beside(start)?;
            if arrive.y - GRIP_HEIGHT - hook.y > ROPE_LENGTH {
                return None;
            }
            Way::Rappel { hook }
        };
        Some(Link {
            to,
            leave: start.last,
            arrive,
            way,
        })
    }

    /// Where a hook holds on to a wall: just above his hands at its lowest place.
    fn hook_beside(&self, wall: &Perch) -> Option<Pos2> {
        let Surface::Wall(facing) = wall.surface else {
            return None;
        };
        let edge = self.boxes[wall.on_box?].top();
        let height = (wall.last.y - HAND_HEIGHT - 20.0).max(edge);
        Some(pos2(wall.last.x + facing * WALL_GAP, height))
    }

    /// Hook on to the bottom of a box somewhere above, swing, and let go.
    fn imagine_swing(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let direction = random_direction();
        let leave = near_end(start, -direction);
        let above = self.boxes[fastrand::usize(1..self.boxes.len())];
        let hook = pos2(
            random_between(above.left() + 6.0, above.right() - 6.0),
            above.bottom(),
        );

        let hands = leave - vec2(0.0, GRIP_HEIGHT);
        let rope = hands - hook;
        let start_angle = rope.x.atan2(rope.y);
        let good_angle = (0.4..1.1).contains(&(-start_angle * direction));
        if !good_angle || !(80.0..ROPE_LENGTH).contains(&rope.length()) {
            return None;
        }
        let swing = Swing {
            hook,
            length: rope.length(),
            start_angle,
            release_angle: direction * random_between(0.2, 0.95) * start_angle.abs(),
        };

        // After letting go he flies on, so work out where he comes down.
        let release = swing.hands_at(swing.release_angle) + vec2(0.0, GRIP_HEIGHT);
        let velocity = swing.velocity_at(swing.release_angle);
        let highest = release.y - velocity.y.min(0.0).powi(2) / (2.0 * GRAVITY);
        let drop = goal.first.y - highest;
        if !(4.0..DEEPEST_DROP).contains(&drop) {
            return None;
        }
        let flight_time = -velocity.y.min(0.0) / GRAVITY + (2.0 * drop / GRAVITY).sqrt();
        let arrive = pos2(release.x + velocity.x * flight_time, goal.first.y);

        let possible = goal.has(arrive)
            && (arrive.x - leave.x).abs() > 130.0
            && self.can_swing(&swing)
            && self.can_leap(release, (velocity, flight_time));
        possible.then_some(Link {
            to,
            leave,
            arrive,
            way: Way::Swing(swing),
        })
    }

    /// Hook on to an edge high above and be hauled up to the wall below it.
    fn imagine_haul(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let Surface::Wall(facing) = goal.surface else {
            return None;
        };
        // The rope only takes him to the bottom of the wall. The rest is climbing.
        let arrive = goal.last;
        let away = random_between(0.0, 150.0);
        let leave = pos2(arrive.x - facing * away, start.first.y);
        let height = leave.y - arrive.y;
        if !start.has(leave) || height < 50.0 || away > height {
            return None;
        }
        let blocked = (1..20).any(|step| {
            let feet = leave + (arrive - leave) * (step as f32 / 20.0);
            self.hits_body(feet - vec2(0.0, 1.0), BODY_HEIGHT, 6.0)
        });
        let hook = self.hook_beside(goal)?;
        let hand = leave - vec2(0.0, GRIP_HEIGHT);
        (!blocked && hand.distance(hook) < ROPE_LENGTH).then_some(Link {
            to,
            leave,
            arrive,
            way: Way::Haul { hook },
        })
    }

    /// Finds the tops he can reach from the floor and come back from.
    fn find_destinations(&mut self) {
        let mut can_return = vec![false; self.perches.len()];
        let mut can_reach = vec![false; self.perches.len()];
        can_return[0] = true;
        can_reach[0] = true;
        // Spread out from the floor until nothing new turns up.
        for _ in 0..self.perches.len() {
            for from in 0..self.perches.len() {
                for link in &self.links[from] {
                    can_reach[link.to] |= can_reach[from];
                    can_return[from] |= can_return[link.to];
                }
            }
        }
        self.destinations = (0..self.perches.len())
            .filter(|p| self.perches[*p].is_top() && can_reach[*p] && can_return[*p])
            .collect();
    }

    /// How much room there is above a pair of feet.
    pub fn headroom(&self, feet: Pos2) -> f32 {
        let above = self.boxes.iter().filter(|b| {
            b.bottom() < feet.y && feet.x > b.left() - 10.0 && feet.x < b.right() + 10.0
        });
        above.map(|b| feet.y - b.bottom()).fold(feet.y, f32::min)
    }

    fn hits_a_box(&self, area: Rect) -> bool {
        self.boxes.iter().any(|b| b.intersects(area))
    }

    fn hits_body(&self, feet: Pos2, height: f32, half_width: f32) -> bool {
        self.hits_a_box(Rect::from_min_max(
            feet - vec2(half_width, height),
            feet + vec2(half_width, 0.0),
        ))
    }

    /// Can he fly this way without bumping into a box?
    fn can_leap(&self, start: Pos2, (velocity, flight_time): (Vec2, f32)) -> bool {
        const STEPS: usize = 24;
        (0..=STEPS).all(|step| {
            let time = flight_time * (0.02 + 0.96 * step as f32 / STEPS as f32);
            let feet = start + velocity * time + vec2(0.0, GRAVITY * time * time / 2.0);
            let on_screen = feet.x > 8.0 && feet.x < self.size.x - 8.0;
            on_screen && !self.hits_body(feet - vec2(0.0, 0.5), BODY_HEIGHT, 5.0)
        })
    }

    /// Can he swing without bumping into a box? He pulls his legs up on the way.
    fn can_swing(&self, swing: &Swing) -> bool {
        const STEPS: usize = 24;
        (1..=STEPS).all(|step| {
            let part = step as f32 / STEPS as f32;
            let angle = swing.start_angle + part * (swing.release_angle - swing.start_angle);
            let hands = swing.hands_at(angle);
            !self.hits_body(hands + vec2(0.0, 44.0), 44.0, 5.0)
        })
    }
}

/// Is this jump something a very skilled person could do?
fn human_jump(start: Surface, goal: Surface, leave: Pos2, arrive: Pos2) -> bool {
    let rise = leave.y - arrive.y;
    let (highest, deepest, fastest) = match (start, goal) {
        (Surface::Top, Surface::Top) => (HIGHEST_JUMP, DEEPEST_DROP, FASTEST_JUMP),
        (Surface::Top, Surface::Wall(_)) => (HIGHEST_GRAB, 30.0, FASTEST_JUMP),
        (Surface::Wall(_), Surface::Top) => (12.0, DEEPEST_DROP_FROM_WALL, FASTEST_WALL_JUMP),
        (Surface::Wall(_), Surface::Wall(_)) => (12.0, 50.0, FASTEST_WALL_JUMP),
    };
    // Leaping off a wall is always away from it, with at least enough room to turn around.
    let away = match start {
        Surface::Wall(facing) => (arrive.x - leave.x) * -facing > 8.0,
        Surface::Top => true,
    };
    let speed = launch(leave, arrive).0.x.abs();
    away && rise <= highest && -rise <= deepest && speed <= fastest
}

/// The push needed to fly from `start` to `land`, and how long the flight takes.
pub fn launch(start: Pos2, land: Pos2) -> (Vec2, f32) {
    let distance = land.x - start.x;
    let clearance = 6.0 + 0.12 * distance.abs().min(200.0);
    let top = start.y.min(land.y) - clearance;

    let time_up = (2.0 * (start.y - top) / GRAVITY).sqrt();
    let time_down = (2.0 * (land.y - top) / GRAVITY).sqrt();
    let flight_time = time_up + time_down;
    (
        vec2(distance / flight_time, -GRAVITY * time_up),
        flight_time,
    )
}

/// The end he meets first when he comes towards a top in this direction.
fn near_end(perch: &Perch, direction: f32) -> Pos2 {
    if direction > 0.0 {
        perch.first
    } else {
        perch.last
    }
}

/// 1.0 is to the right, -1.0 is to the left.
pub fn random_direction() -> f32 {
    if fastrand::bool() { 1.0 } else { -1.0 }
}

pub fn random_between(low: f32, high: f32) -> f32 {
    low + (high - low) * fastrand::f32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_can_get_almost_everywhere_on_a_busy_screen() {
        fastrand::seed(1);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        let share = world.destinations.len() as f32 / world.boxes.len() as f32;
        println!(
            "{} of {} boxes",
            world.destinations.len(),
            world.boxes.len()
        );
        for (number, b) in world.boxes.iter().enumerate() {
            if !world.destinations.contains(&number) {
                println!("can't use box {number}: {b}");
            }
        }
        assert!(share > 0.8);
    }

    #[test]
    fn there_is_always_room_to_crawl() {
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        for perch in world.perches.iter().filter(|perch| perch.is_top()) {
            for step in 0..=20 {
                let place = perch.first + (perch.last - perch.first) * (step as f32 / 20.0);
                assert!(world.headroom(place) >= CRAWLING_ROOM, "{place}");
            }
        }
    }

    #[test]
    fn drops_and_ropes_stay_within_human_limits() {
        fastrand::seed(2);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        for link in world.links.iter().flatten() {
            let drop = link.arrive.y - link.leave.y;
            let hand = link.leave - vec2(0.0, GRIP_HEIGHT);
            match link.way {
                Way::Jump | Way::LetGo => assert!(drop <= DEEPEST_DROP, "a drop of {drop}"),
                Way::Haul { hook } => assert!(hand.distance(hook) <= ROPE_LENGTH),
                Way::Rappel { hook } => {
                    assert!(link.arrive.y - GRIP_HEIGHT - hook.y <= ROPE_LENGTH);
                }
                Way::Swing(swing) => assert!(swing.length <= ROPE_LENGTH),
                Way::PullUp | Way::LowerDown => {}
            }
        }
    }
}
