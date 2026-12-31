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
/// The same when he hangs under the top bar. His head must fit below it.
pub const BAR_HEIGHT: f32 = 68.0;
/// Where he can stand upright, crawl, and only just squeeze through.
pub const STANDING_ROOM: f32 = 72.0;
pub const CRAWLING_ROOM: f32 = 34.0;
#[cfg(test)]
const SQUEEZING_ROOM: f32 = 24.0;

const BODY_HEIGHT: f32 = 66.0;
/// The edges of windows are thinner than this.
const THIN: f32 = 10.0;
/// Jumping up onto something, and jumping up to grab something.
const HIGHEST_JUMP: f32 = 45.0;
const HIGHEST_GRAB: f32 = 60.0;
/// Kicking off one wall to get higher up on another, about a metre.
const HIGHEST_WALL_JUMP: f32 = 38.0;
/// About three metres. Anything deeper needs a wall or a rope.
const DEEPEST_DROP: f32 = 115.0;
const DEEPEST_DROP_FROM_WALL: f32 = 125.0;
/// About seven metres of rope, from his hand to the hook.
const ROPE_LENGTH: f32 = 260.0;
const FASTEST_JUMP: f32 = 330.0;
const FASTEST_WALL_JUMP: f32 = 250.0;

/// Somewhere he can be: on top of a box, hanging on a wall, or hanging under the top bar.
pub struct Perch {
    pub surface: Surface,
    /// The two ends, as places for his feet. On top of a box from left to right, and
    /// on a wall from high to low.
    pub first: Pos2,
    pub last: Pos2,
    /// The box it belongs to. The sides of the screen and pipes have none.
    pub on_box: Option<usize>,
    /// On a wall, the height where it ends. Below that his feet dangle.
    pub wall_end: f32,
    /// He hangs in the middle of a thin edge, like on a bar in a gym.
    pub is_bar: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Top,
    /// The wall is to his right (1.0) or to his left (-1.0).
    Wall(f32),
    /// Below the top bar, which he uses like monkey bars.
    Under,
}

impl Perch {
    pub fn is_top(&self) -> bool {
        self.surface == Surface::Top
    }

    /// Is there this much ground on both sides of `x`?
    pub fn has_room_around(&self, x: f32, room: f32) -> bool {
        x - room > self.first.x && x + room < self.last.x
    }

    /// Is this the same place in another world, give or take a little?
    pub fn is_same_as(&self, other: &Perch) -> bool {
        self.surface == other.surface
            && self.first.distance(other.first) < 40.0
            && self.last.distance(other.last) < 40.0
    }

    pub fn is_under(&self) -> bool {
        self.surface == Surface::Under
    }

    /// Does a box start right where this wall is? Then he can climb onto it from here.
    fn is_beside(&self, b: &Rect) -> bool {
        let corner = match self.surface {
            Surface::Wall(facing) if facing > 0.0 => b.left() - WALL_GAP,
            Surface::Wall(_) => b.right() + WALL_GAP,
            Surface::Top | Surface::Under => return false,
        };
        let hang = b.top() + HAND_HEIGHT;
        !self.is_bar
            && (corner - self.first.x).abs() < 1.0
            && (self.first.y - 1.0..self.last.y + 1.0).contains(&hang)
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

impl Post {
    fn starts_at(&self, x: f32, y: f32) -> bool {
        (self.x - x).abs() < 1.0 && (self.top - y).abs() < 1.0
    }

    fn ends_at(&self, x: f32, y: f32) -> bool {
        (self.x - x).abs() < 1.0 && (self.bottom - y).abs() < 1.0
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
    /// Throw the hook over an edge high above and climb up the rope, hand over hand.
    ClimbRope,
    /// Hook the rope to the edge he hangs from, and slide down.
    SlideDownRope,
    /// Get hold of the top bar from close by, or get from there to a wall.
    Reach,
}

impl Way {
    pub fn needs_rope(self) -> bool {
        matches!(self, Way::Swing(_) | Way::ClimbRope | Way::SlideDownRope)
    }
}

/// The side of a window, or a line between two panels.
#[derive(Clone, Copy)]
pub struct Post {
    pub x: f32,
    pub top: f32,
    pub bottom: f32,
}

pub struct World {
    pub size: Vec2,
    /// Box 0 is the floor, or its left part when the Dock stands in the middle. In screen
    /// coordinates, a bigger `y` is lower down.
    pub boxes: Vec<Rect>,
    /// True for the made-up course. The real things on a screen can be seen already, but
    /// made-up ones have to be drawn.
    pub is_practice: bool,
    /// Thin upright lines that he can climb like a drainpipe. They don't block his way.
    pub posts: Vec<Post>,
    pub perches: Vec<Perch>,
    /// For every perch, the ways that lead away from it.
    pub links: Vec<Vec<Link>>,
    /// The tops that he can get to from the floor, and also get back from.
    pub destinations: Vec<usize>,
}

/// The things on a busy screen with a chat window, as left, top, right, bottom.
/// He practises here with `--practice`, and so do the tests.
const BUSY_SCREEN: &[[f32; 4]] = &[
    // A side bar.
    [18.0, 56.0, 73.0, 73.0],
    [18.0, 91.0, 90.0, 107.0],
    [18.0, 124.0, 144.0, 142.0],
    [18.0, 159.0, 118.0, 175.0],
    [18.0, 193.0, 112.0, 210.0],
    [18.0, 227.0, 139.0, 244.0],
    [18.0, 257.0, 91.0, 274.0],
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
    [1014.0, 90.0, 1477.0, 156.0],
    [1014.0, 196.0, 1420.0, 262.0],
    [1014.0, 302.0, 1477.0, 366.0],
    [932.0, 401.0, 1438.0, 438.0],
    [932.0, 478.0, 1400.0, 540.0],
    [932.0, 586.0, 1477.0, 652.0],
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
    [180.0, 72.0, 250.0, 87.0],
    [212.0, 134.0, 268.0, 149.0],
    [176.0, 192.0, 246.0, 207.0],
    [208.0, 250.0, 268.0, 265.0],
    [176.0, 312.0, 240.0, 327.0],
    [926.0, 130.0, 984.0, 144.0],
    [926.0, 215.0, 984.0, 229.0],
    [926.0, 300.0, 984.0, 314.0],
];
/// The lines between the panels of that window, from top to bottom.
const BUSY_SCREEN_LINES: [f32; 2] = [287.5, 897.0];
const BUSY_SCREEN_SIZE: Vec2 = vec2(1512.0, 885.0);

impl World {
    pub fn busy_screen(size: Vec2) -> Self {
        let scale = size / BUSY_SCREEN_SIZE;
        let place = |x: f32, y: f32| pos2(x * scale.x, y * scale.y);
        let mut boxes = vec![Rect::from_min_max(pos2(0.0, size.y - 5.0), size.to_pos2())];
        boxes.extend(BUSY_SCREEN.iter().map(|[left, top, right, bottom]| {
            Rect::from_min_max(place(*left, *top), place(*right, *bottom))
        }));
        let posts = BUSY_SCREEN_LINES.map(|x| Post {
            x: x * scale.x,
            top: 40.0,
            bottom: size.y,
        });
        Self::new(size, &boxes, &posts, true)
    }

    /// The first box has to be the floor.
    pub fn new(size: Vec2, boxes: &[Rect], posts: &[Post], is_practice: bool) -> Self {
        let mut world = Self {
            size,
            boxes: boxes.to_vec(),
            is_practice,
            posts: posts.to_vec(),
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
                wall_end: b.top(),
                is_bar: false,
            });
        }
        for number in 1..self.boxes.len() {
            let b = self.boxes[number];
            for (facing, x) in [(1.0, b.left()), (-1.0, b.right())] {
                if self.posts.iter().any(|post| post.ends_at(x, b.top())) {
                    continue; // The wall of that post comes all the way down here.
                }
                // The side of a window goes on below the ledge along its top.
                let post = self.posts.iter().find(|post| post.starts_at(x, b.top()));
                let (end, lowest) = match post {
                    Some(post) => (post.bottom, self.lowest_hang(post)),
                    None => (b.bottom(), b.bottom() + HAND_HEIGHT - 8.0),
                };
                self.add_wall(facing, x, (b.top(), end), lowest, Some(number));
            }
            if b.height() < THIN {
                self.add_bars(number);
            }
        }
        for post in self.posts.clone() {
            for facing in [1.0, -1.0] {
                // A ledge at the top of the post is in his way on one side, and has
                // made a wall of the other side already.
                let corner = |b: &&Rect| {
                    let end = if facing > 0.0 { b.left() } else { b.right() };
                    post.starts_at(end, b.top())
                };
                if self.boxes.iter().any(|b| corner(&b)) {
                    continue;
                }
                let blocked = |b: &Rect| {
                    post.starts_at(b.left(), b.top()) || post.starts_at(b.right(), b.top())
                };
                let lower = if self.boxes.iter().any(blocked) {
                    36.0
                } else {
                    0.0
                };
                let height = (post.top + lower, post.bottom);
                self.add_wall(facing, post.x, height, self.lowest_hang(&post), None);
            }
        }
        // The sides of the screen. He stays far enough inside for his elbows to be seen.
        for (facing, x) in [(1.0, self.size.x - 17.0), (-1.0, 17.0)] {
            let top = self.ceiling() + 4.0;
            self.add_wall(facing, x, (top, self.size.y), self.size.y, None);
        }
        // Only a real screen has a top bar.
        if let Some(bar) = self.boxes.iter().position(|b| b.top() < 0.0) {
            let bottom = self.boxes[bar].bottom();
            self.perches.push(Perch {
                surface: Surface::Under,
                first: pos2(40.0, bottom + BAR_HEIGHT),
                last: pos2(self.size.x - 40.0, bottom + BAR_HEIGHT),
                on_box: Some(bar),
                wall_end: bottom,
                is_bar: false,
            });
        }
    }

    /// How low his feet can be on this post. When the bottom edge of the window starts
    /// where the post ends, he can hang from that corner.
    fn lowest_hang(&self, post: &Post) -> f32 {
        let is_corner =
            |b: &Rect| post.ends_at(b.left(), b.top()) || post.ends_at(b.right(), b.top());
        if self.boxes.iter().any(is_corner) {
            post.bottom + HAND_HEIGHT
        } else {
            post.bottom
        }
    }

    /// Places along a thin edge where he can hang from it. They are only of use where he
    /// can stand below, close enough to jump up or at least to throw his rope.
    fn add_bars(&mut self, number: usize) {
        let edge = self.boxes[number];
        let mut facing = random_direction();
        let mut x = edge.left() + 40.0;
        while x < edge.right() - 40.0 {
            let grounds = self.boxes.iter().filter(|b| {
                let depth = b.top() - edge.top();
                let in_reach = depth > STANDING_ROOM && depth < HAND_HEIGHT + ROPE_LENGTH;
                in_reach && x > b.left() + 10.0 && x < b.right() - 10.0
            });
            // Whatever is in between would be in his way, so only look at the nearest.
            let ground = grounds.map(|b| b.top()).fold(f32::INFINITY, f32::min);
            if ground.is_finite() {
                let feet = pos2(x, (edge.top() + HAND_HEIGHT).min(ground - 4.0));
                self.perches.push(Perch {
                    surface: Surface::Wall(facing),
                    first: feet,
                    last: feet,
                    on_box: Some(number),
                    wall_end: edge.bottom(),
                    is_bar: true,
                });
                facing = -facing;
            }
            x += 110.0;
        }
    }

    /// Adds a wall if there is room beside it. A box underneath cuts it short.
    fn add_wall(
        &mut self,
        facing: f32,
        wall_x: f32,
        (top, wall_end): (f32, f32),
        lowest: f32,
        on_box: Option<usize>,
    ) {
        let x = wall_x - facing * WALL_GAP;
        let mut lowest = lowest.max(top + HAND_HEIGHT);
        // The top bar is above every wall, so it is never in the way.
        for b in self.boxes.iter().filter(|b| b.top() >= 0.0) {
            let beside = b.left() < x + WALL_GAP - 1.0 && b.right() > x - WALL_GAP + 1.0;
            if beside && b.bottom() > top - 30.0 {
                lowest = lowest.min(b.top() - 4.0);
            }
        }
        // If the ground is close he can't hang at full length, but a chest-high edge
        // is still easy to climb.
        let highest = lowest.min(top + HAND_HEIGHT);
        if highest >= top + 40.0 && x > 24.0 && x < self.size.x - 24.0 {
            self.perches.push(Perch {
                surface: Surface::Wall(facing),
                first: pos2(x, highest),
                last: pos2(x, lowest),
                on_box,
                wall_end,
                is_bar: false,
            });
        }
    }

    fn find_links(&mut self) {
        let count = self.perches.len();
        self.links = (0..count)
            .map(|from| {
                let others = (0..count).filter(|to| *to != from);
                let mut ways: Vec<Link> =
                    others.flat_map(|to| self.ways_between(from, to)).collect();
                if self.perches[from].is_top() {
                    let swings = (0..20_000).filter_map(|_| self.imagine_swing(from));
                    ways.extend(swings.take(8));
                }
                ways
            })
            .collect();
    }

    /// Imagines different ways across and keeps a few that work.
    fn ways_between(&self, from: usize, to: usize) -> Vec<Link> {
        let (start, goal) = (&self.perches[from], &self.perches[to]);
        let several = |tries: usize, imagine: &dyn Fn() -> Option<Link>| -> Vec<Link> {
            (0..tries).filter_map(|_| imagine()).take(3).collect()
        };

        if start.is_under() || goal.is_under() {
            return several(12, &|| self.by_the_top_bar(start, goal, to));
        }

        let same_box = start.on_box.is_some() && start.on_box == goal.on_box;
        let corner = |wall: &Perch, top: &Perch| {
            let b = top.on_box.filter(|_| top.is_top());
            b.is_some_and(|b| wall.is_beside(&self.boxes[b]))
        };
        if same_box || corner(start, goal) || corner(goal, start) {
            return self.over_edge(start, goal, to).into_iter().collect();
        }
        let mut ways = several(60, &|| self.imagine_jump(start, goal, to));
        ways.extend(self.straight_down(start, goal, to));
        ways.extend(self.up_a_rope(start, goal, to));
        // Where he can climb up a rope, he can also slide back down.
        ways.extend(self.up_a_rope(goal, start, from).map(|up| Link {
            to,
            leave: up.arrive,
            arrive: up.leave,
            way: Way::SlideDownRope,
        }));
        ways
    }

    /// Ways up to the top bar and down from it.
    fn by_the_top_bar(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let goes_up = goal.is_under();
        let (bar, other) = if goes_up {
            (goal, start)
        } else {
            (start, goal)
        };
        let (hang, there, way) = if let Surface::Wall(facing) = other.surface {
            // From the upper end of a wall he can just reach over.
            let there = other.place_near(bar.first.y);
            let hang = pos2(there.x - facing * 34.0, bar.first.y);
            let is_close = (there.y - hang.y).abs() < 30.0 && !other.is_bar;
            (is_close && bar.has(hang)).then_some((hang, there, Way::Reach))?
        } else {
            let x = other.random_place().x;
            let (hang, there) = (pos2(x, bar.first.y), pos2(x, other.first.y));
            let depth = there.y - hang.y;
            let way = match goes_up {
                _ if !(3.0..ROPE_LENGTH).contains(&depth) => return None,
                true if depth <= HIGHEST_GRAB => Way::Reach,
                true => Way::ClimbRope,
                false if depth <= DEEPEST_DROP_FROM_WALL => Way::LetGo,
                false => Way::SlideDownRope,
            };
            let column = Rect::from_min_max(hang, there).expand2(vec2(WALL_GAP - 1.0, -1.0));
            let is_free = bar.has(hang) && !self.hits_a_box(column, None);
            is_free.then_some((hang, there, way))?
        };
        let (leave, arrive) = if goes_up {
            (there, hang)
        } else {
            (hang, there)
        };
        Some(Link {
            to,
            leave,
            arrive,
            way,
        })
    }

    /// From the ground right below a bar that is too high to jump to.
    fn up_a_rope(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let leave = pos2(goal.first.x, start.first.y);
        let rise = leave.y - goal.first.y;
        let too_high = (HIGHEST_GRAB..ROPE_LENGTH).contains(&rise);
        let way_up = Rect::from_min_max(goal.first, leave).expand2(vec2(5.0, -1.0));
        let possible = start.is_top()
            && goal.is_bar
            && too_high
            && start.has(leave)
            && !self.hits_a_box(way_up, None);
        possible.then_some(Link {
            to,
            leave,
            arrive: goal.first,
            way: Way::ClimbRope,
        })
    }

    /// Between the top of a box and the walls at its edges.
    fn over_edge(&self, start: &Perch, goal: &Perch, to: usize) -> Option<Link> {
        let top = if start.is_top() {
            start.first.y
        } else {
            goal.first.y
        };
        // A tall wall can pass by several edges. Hang from the right one.
        let hang = |wall: &Perch| wall.place_near(top + HAND_HEIGHT);
        let inside = |wall: &Perch, facing: f32| {
            let inwards = facing * (WALL_GAP + 12.0);
            pos2(wall.first.x + inwards, top)
        };
        let (leave, arrive, way) = match (start.surface, goal.surface) {
            (Surface::Wall(facing), Surface::Top) => {
                (hang(start), inside(start, facing), Way::PullUp)
            }
            (Surface::Top, Surface::Wall(facing)) => {
                (inside(goal, facing), hang(goal), Way::LowerDown)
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
                let leave = start.place_near(goal.first.y + random_between(-80.0, 20.0));
                (leave, edge - facing * vec2(landing, 0.0))
            }
            (Surface::Wall(facing), Surface::Wall(other)) => {
                if facing == other {
                    return None;
                }
                let arrive = goal.random_place();
                (
                    start.place_near(arrive.y + random_between(-50.0, HIGHEST_WALL_JUMP)),
                    arrive,
                )
            }
            _ => return None,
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
        // On a bar his hands touch the edge, and that is not a bump. Leaving it backwards
        // would need a wall to kick off from.
        let bar = goal.on_box.filter(|_| goal.is_bar);
        let possible = !start.is_bar
            && start.has(leave)
            && goal.has(arrive)
            && human_jump(start.surface, goal.surface, leave, arrive)
            && self.can_leap(leave, launch(leave, arrive), bar);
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
        let good_drop = (3.0..DEEPEST_DROP_FROM_WALL).contains(&drop);
        if !good_drop || !goal.has(arrive) || self.hits_a_box(column, None) {
            return None;
        }
        Some(Link {
            to,
            leave: start.last,
            arrive,
            way: Way::LetGo,
        })
    }

    /// Jump off an edge, hook on to the bottom of a box in mid-air, swing, and let go.
    fn imagine_swing(&self, from: usize) -> Option<Link> {
        let start = &self.perches[from];
        let direction = random_direction();
        let leave = near_end(start, -direction);
        let jump = vec2(
            direction * random_between(200.0, 290.0),
            -random_between(80.0, 240.0),
        );
        let catch_time = random_between(0.25, 0.6);
        let above = *fastrand::choice(&self.boxes[1..])?;
        let hook = pos2(
            random_between(above.left() + 6.0, above.right() - 6.0),
            above.bottom(),
        );

        let falling = vec2(0.0, GRAVITY * catch_time);
        let feet = leave + (jump + falling / 2.0) * catch_time;
        let rope = feet - vec2(0.0, GRIP_HEIGHT) - hook;
        let start_angle = rope.x.atan2(rope.y);
        let good_angle = (0.35..1.15).contains(&(-start_angle * direction));
        if !good_angle || !(70.0..ROPE_LENGTH).contains(&rope.length()) {
            return None;
        }
        // The rope only lets him move along its arc, so that part of his speed is kept.
        let along = direction * vec2(start_angle.cos(), -start_angle.sin());
        let swing = Swing {
            jump,
            catch_time,
            hook,
            length: rope.length(),
            start_angle,
            start_speed: (jump + falling).dot(along),
            release_angle: direction * random_between(0.25, 1.0),
        };
        let slowest = swing.speed_at(swing.release_angle);
        if swing.start_speed < 80.0 || slowest < 90.0 {
            return None;
        }

        // After letting go he flies on. Does he come down on top of something?
        let release = swing.hands_at(swing.release_angle) + vec2(0.0, GRIP_HEIGHT);
        let velocity = swing.velocity_at(swing.release_angle);
        let highest = release.y - velocity.y.min(0.0).powi(2) / (2.0 * GRAVITY);
        let lands_on = |goal: &Perch| {
            let drop = goal.first.y - highest;
            let flight_time = time_to_fall(goal.first.y - release.y, velocity.y);
            let arrive = pos2(release.x + velocity.x * flight_time, goal.first.y);
            let good = goal.is_top()
                && (4.0..DEEPEST_DROP).contains(&drop)
                && goal.has(arrive)
                && (arrive.x - leave.x).abs() > 130.0
                && self.can_leap(release, (velocity, flight_time), None);
            good.then_some(arrive)
        };
        if !self.can_leap(leave, (jump, catch_time), None) || !self.can_swing(&swing) {
            return None;
        }
        let mut goals = self.perches.iter().enumerate();
        let (to, arrive) = goals.find_map(|(to, goal)| Some((to, lands_on(goal)?)))?;
        let way = Way::Swing(swing);
        (to != from).then_some(Link {
            to,
            leave,
            arrive,
            way,
        })
    }

    /// Finds the tops, and the top bar, that he can reach from the floor and come back from.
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
            .filter(|p| {
                !matches!(self.perches[*p].surface, Surface::Wall(_))
                    && can_reach[*p]
                    && can_return[*p]
            })
            .collect();
    }

    /// How much room there is above a pair of feet.
    pub fn headroom(&self, feet: Pos2) -> f32 {
        let above = self.boxes.iter().filter(|b| {
            b.bottom() < feet.y && feet.x > b.left() - 10.0 && feet.x < b.right() + 10.0
        });
        above.map(|b| feet.y - b.bottom()).fold(feet.y, f32::min)
    }

    /// Where the bar is that a flag in this place hangs from, if it hangs at all.
    pub fn bar_above(&self, flag: Pos2) -> Option<f32> {
        let bar = self.perches.iter().find(|p| p.is_under() && p.has(flag));
        bar.map(|bar| bar.first.y - BAR_HEIGHT)
    }

    /// Is there any way that ends right here?
    pub fn has_link_to(&self, perch: usize, place: Pos2) -> bool {
        let mut links = self.links.iter().flatten();
        links.any(|link| link.to == perch && link.arrive.distance(place) < 1.0)
    }

    /// The top right below these feet, if he can fall that far without getting hurt.
    pub fn ground_below(&self, feet: Pos2) -> Option<(usize, Pos2)> {
        let below = self.perches.iter().enumerate().filter(|(_, perch)| {
            let has_room = feet.x > perch.first.x + 45.0 && feet.x < perch.last.x - 45.0;
            let depth = perch.first.y - feet.y;
            perch.is_top() && has_room && (20.0..DEEPEST_DROP_FROM_WALL).contains(&depth)
        });
        let nearest = below.min_by(|a, b| a.1.first.y.total_cmp(&b.1.first.y))?;
        let land = pos2(feet.x, nearest.1.first.y);
        let column = Rect::from_min_max(feet, land).expand2(vec2(WALL_GAP - 1.0, -1.0));
        (!self.hits_a_box(column, None)).then_some((nearest.0, land))
    }

    /// The bottom of the top bar, if there is one. He can't get above that.
    fn ceiling(&self) -> f32 {
        let bar = self.boxes.iter().find(|b| b.top() <= 0.0);
        bar.map_or(36.0, |bar| bar.bottom())
    }

    /// Is this the ground that goes all the way down, without a side to sit on?
    pub fn is_floor(&self, perch: usize) -> bool {
        self.perches[perch].first.y > self.size.y - 20.0
    }

    /// The lowest quarter of the screen: the floor, the Dock, and what hangs just above.
    pub fn is_low(&self, perch: usize) -> bool {
        self.perches[perch].first.y > self.size.y * 0.75
    }

    fn hits_a_box(&self, area: Rect, except: Option<usize>) -> bool {
        let mut boxes = self.boxes.iter().enumerate();
        boxes.any(|(number, b)| Some(number) != except && b.intersects(area))
    }

    fn hits_body(&self, feet: Pos2, height: f32, except: Option<usize>) -> bool {
        let body = Rect::from_min_max(feet - vec2(5.0, height), feet + vec2(5.0, 0.0));
        self.hits_a_box(body, except)
    }

    /// Can he fly this way without bumping into a box, except for the one he wants to grab?
    fn can_leap(
        &self,
        start: Pos2,
        (velocity, flight_time): (Vec2, f32),
        except: Option<usize>,
    ) -> bool {
        const STEPS: usize = 24;
        (0..=STEPS).all(|step| {
            let time = flight_time * (0.02 + 0.96 * step as f32 / STEPS as f32);
            let feet = start + velocity * time + vec2(0.0, GRAVITY * time * time / 2.0);
            let on_screen = feet.x > 24.0 && feet.x < self.size.x - 24.0;
            on_screen && !self.hits_body(feet - vec2(0.0, 0.5), BODY_HEIGHT, except)
        })
    }

    /// Can he swing without bumping into a box, or dragging his feet over one?
    fn can_swing(&self, swing: &Swing) -> bool {
        const STEPS: usize = 24;
        (1..=STEPS).all(|step| {
            let part = step as f32 / STEPS as f32;
            let angle = swing.start_angle + part * (swing.release_angle - swing.start_angle);
            let hands = swing.hands_at(angle);
            !self.hits_body(hands + vec2(0.0, GRIP_HEIGHT), GRIP_HEIGHT, None)
        })
    }
}

/// Is this jump something a very skilled person could do?
fn human_jump(start: Surface, goal: Surface, leave: Pos2, arrive: Pos2) -> bool {
    let rise = leave.y - arrive.y;
    let (highest, deepest, fastest) = match (start, goal) {
        (Surface::Top, Surface::Top) => (HIGHEST_JUMP, DEEPEST_DROP, FASTEST_JUMP),
        (Surface::Top, Surface::Wall(_)) => (HIGHEST_GRAB, 30.0, FASTEST_JUMP),
        (Surface::Wall(_), Surface::Top) => (20.0, DEEPEST_DROP_FROM_WALL, FASTEST_WALL_JUMP),
        (Surface::Wall(_), Surface::Wall(_)) => (HIGHEST_WALL_JUMP, 50.0, FASTEST_WALL_JUMP),
        _ => return false,
    };
    // Leaping off a wall is always away from it, with at least enough room to turn around.
    let away = match start {
        Surface::Wall(facing) => (arrive.x - leave.x) * -facing > 8.0,
        _ => true,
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

/// How long he falls until he is this far below, if he starts at this speed.
pub fn time_to_fall(depth: f32, speed: f32) -> f32 {
    ((speed * speed + 2.0 * GRAVITY * depth).max(0.0).sqrt() - speed) / GRAVITY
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
    fn there_is_always_room_to_squeeze_through() {
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        for perch in world.perches.iter().filter(|perch| perch.is_top()) {
            for step in 0..=20 {
                let place = perch.first + (perch.last - perch.first) * (step as f32 / 20.0);
                assert!(world.headroom(place) >= SQUEEZING_ROOM, "{place}");
            }
        }
    }

    #[test]
    fn drops_and_ropes_stay_within_human_limits() {
        fastrand::seed(2);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        for link in world.links.iter().flatten() {
            let drop = link.arrive.y - link.leave.y;
            match link.way {
                Way::Jump | Way::LetGo => {
                    assert!(drop <= DEEPEST_DROP_FROM_WALL, "a drop of {drop}");
                }
                Way::Swing(swing) => assert!(swing.length <= ROPE_LENGTH),
                Way::Reach | Way::PullUp | Way::LowerDown | Way::ClimbRope | Way::SlideDownRope => {
                }
            }
        }
    }
}
