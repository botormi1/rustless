//! Run himself: his body, and how it carries out the plans his mind makes.

use crate::mind::{Gesture, Leap, Mind, Step};
use crate::parkour::Landing;
use crate::pose::{CLIMB_STRIDE, CRAWL_STRIDE, Pose, Skeleton, smooth as ease, stride_length};
use crate::rope::{GRIP_HEIGHT, Swing};
use crate::scarf::Scarf;
use crate::world::{
    GRAVITY, HAND_HEIGHT, STANDING_ROOM, Surface, WALL_GAP, World, launch, random_between,
};
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const ACCELERATION: f32 = 750.0;
const BRAKING: f32 = 950.0;
const ROLL_DISTANCE: f32 = 92.0;
const CLIMB_SPEED: f32 = 80.0;
const CRAWL_SPEED: f32 = 60.0;
const RAPPEL_SPEED: f32 = 190.0;

/// What his body is doing right now.
#[derive(Clone, Copy)]
pub enum Action {
    Stand {
        seconds: f32,
    },
    Move {
        x: f32,
        speed: f32,
    },
    WindUp {
        leap: Leap,
        seconds: f32,
    },
    Fly {
        leap: Leap,
        seconds: f32,
    },
    /// Climbs until his feet are at this height.
    Climb {
        to_y: f32,
    },
    /// `from` is where he hung when he started to pull himself up.
    /// Pulling himself up, played backwards.
    LowerDown {
        to: usize,
        hang: Pos2,
        seconds: f32,
    },
    Shoot {
        hook: Pos2,
        seconds: f32,
    },
    Swing {
        swing: Swing,
        leap: Leap,
    },
    Haul {
        to: usize,
        from: Pos2,
        hang: Pos2,
        seconds: f32,
    },
    Rappel {
        leap: Leap,
    },
    PullUp {
        to: usize,
        from: Pos2,
        seconds: f32,
    },
    Land {
        landing: Landing,
        depth: f32,
        seconds: f32,
    },
    Roll {
        seconds: f32,
    },
    Act(Gesture, f32),
}

/// The rope between his hand and the hook.
#[derive(Clone, Copy)]
pub struct Rope {
    pub hook: Pos2,
    /// How far the hook has flown: 0.0 is in his hand, 1.0 is all the way.
    pub flown: f32,
}

pub struct Run {
    /// The point on the ground between his feet.
    pub position: Pos2,
    pub velocity: Vec2,
    /// 1.0 when he faces right, -1.0 when he faces left.
    pub facing: f32,
    /// Follows `facing` smoothly, so that he visibly turns around.
    pub turn: f32,
    /// Where he is, or where he was last while he flies.
    pub perch: usize,
    /// True while he hangs on a wall instead of standing.
    pub on_wall: bool,
    /// How far below his feet the wall ends. Negative when his feet dangle.
    pub wall_below: f32,
    /// 0.0 when he has room to stand up, 1.0 when he has to crawl.
    pub low: f32,
    /// The angle of the rope while he swings.
    pub rope_angle: f32,
    pub rope: Option<Rope>,
    /// The height of the edge he is climbing over.
    pub edge_y: f32,
    /// True when the current leap ends on a wall.
    pub grabs_next: bool,
    pub action: Action,
    pub action_time: f32,
    /// How far through a pair of steps his legs are, from 0.0 to 1.0.
    pub stride: f32,
    /// Leaning into speeding up and out of slowing down.
    pub sway: f32,
    pub breath: f32,
    pub eyes_closed: bool,
    pub mind: Mind,
    pub scarf: Scarf,
    plan: VecDeque<Step>,
    next_blink: f32,
    pose: Pose,
    /// What is left of the previous pose. It fades, so poses flow into each other.
    leftover: Pose,
}

impl Run {
    pub fn new(world: &World, style: f32) -> Self {
        let position = pos2(600.0, world.perches[0].first.y);
        Self {
            position,
            velocity: Vec2::ZERO,
            facing: 1.0,
            turn: 1.0,
            perch: 0,
            on_wall: false,
            wall_below: 0.0,
            low: 0.0,
            rope_angle: 0.0,
            rope: None,
            edge_y: 0.0,
            grabs_next: false,
            action: Action::Stand { seconds: 1.0 },
            action_time: 0.0,
            stride: 0.0,
            sway: 0.0,
            breath: 0.0,
            eyes_closed: false,
            mind: Mind::new(world, 0, position, style),
            scarf: Scarf::new(position - vec2(0.0, 50.0)),
            plan: VecDeque::new(),
            next_blink: 2.0,
            pose: Pose::default(),
            leftover: Pose::default(),
        }
    }

    /// Moves his whole life forward by `dt` seconds.
    pub fn update(&mut self, dt: f32, world: &World) {
        self.action_time += dt;
        let speed_before = self.velocity.x;

        if self.carry_on(dt, world) {
            self.start_next_step(world);
        }
        let in_the_air = matches!(
            self.action,
            Action::Fly { .. } | Action::Swing { .. } | Action::Haul { .. } | Action::Rappel { .. }
        );
        if self.on_wall {
            self.wall_below = self.wall_bottom(world) - self.position.y;
        } else if !in_the_air {
            self.stay_on_top(world);
        }

        self.update_rope(dt);
        self.update_low(dt, world);
        self.update_feelings(dt);
        self.update_details(dt, speed_before);
        self.update_pose(dt);
        // In the air, on a wall or half over an edge, the scarf has nothing to rest on.
        let over_an_edge = matches!(
            self.action,
            Action::PullUp { .. } | Action::LowerDown { .. }
        );
        let floor = if in_the_air || self.on_wall || over_an_edge {
            f32::INFINITY
        } else {
            world.perches[self.perch].first.y
        };
        self.scarf.update(dt, self.skeleton().neck, floor);
    }

    pub fn skeleton(&self) -> Skeleton {
        self.pose.skeleton(self.position, self.turn)
    }

    /// Continues the current action. Returns true when it is finished.
    fn carry_on(&mut self, dt: f32, world: &World) -> bool {
        match self.action {
            Action::Move { x, speed } => self.move_towards(x, speed, dt),
            Action::WindUp { leap, seconds } => {
                self.position.x += self.velocity.x * dt;
                if self.action_time >= seconds {
                    self.take_off(world, leap);
                }
                false
            }
            Action::Fly { leap, .. } => {
                self.velocity.y += GRAVITY * dt;
                self.position += self.velocity * dt;
                if self.velocity.y > 0.0 && self.position.y >= leap.land.y {
                    self.touch_down(world, leap);
                }
                false
            }
            Action::Climb { to_y } => {
                // Every pull is a surge, and between pulls he slows down.
                let surge = 1.0 + 0.6 * (self.stride * 2.0 * TAU).sin();
                let direction = (to_y - self.position.y).signum();
                let speed = CLIMB_SPEED * surge * (0.6 + 0.5 * self.mind.energy);
                self.velocity.y = direction * speed;
                self.position.y = approach(self.position.y, to_y, speed * dt);
                let there = (self.position.y - to_y).abs() < 0.5;
                if there {
                    self.velocity = Vec2::ZERO;
                }
                there
            }
            Action::PullUp { to, from, seconds } => {
                self.pull_up(world, to, from, self.action_time / seconds)
            }
            Action::Shoot { seconds, .. } => self.action_time >= seconds,
            Action::Swing { swing, leap } => {
                self.swing(swing, leap, dt);
                false
            }
            Action::Haul {
                to,
                from,
                hang,
                seconds,
            } => {
                let progress = ease(self.action_time / seconds);
                self.position = from + (hang - from) * progress;
                if progress >= 1.0 {
                    self.grab(world, to, hang);
                }
                false
            }
            Action::Rappel { leap } => {
                self.velocity.y = approach(self.velocity.y, RAPPEL_SPEED, 600.0 * dt);
                self.position.y += self.velocity.y * dt;
                if self.position.y >= leap.land.y {
                    self.touch_down(world, leap);
                }
                false
            }
            Action::Roll { seconds } => {
                self.position.x += self.velocity.x * dt;
                self.action_time >= seconds
            }
            Action::LowerDown { to, hang, seconds } => {
                let progress = self.action_time / seconds;
                let top = world.perches[self.perch].first.y;
                self.position = self.over_the_edge(hang, top, 1.0 - progress);
                if progress >= 1.0 {
                    self.perch = to;
                    self.on_wall = true;
                }
                progress >= 1.0
            }
            Action::Stand { seconds } | Action::Land { seconds, .. } | Action::Act(_, seconds) => {
                // A soft landing hardly slows him down, so he can run on.
                let lands_softly = matches!(
                    self.action,
                    Action::Land {
                        landing: Landing::Soft,
                        ..
                    }
                );
                let braking = if lands_softly { 200.0 } else { BRAKING };
                self.velocity.x = approach(self.velocity.x, 0.0, braking * dt);
                self.position.x += self.velocity.x * dt;
                self.action_time >= seconds
            }
        }
    }

    /// Looks at the next step of the plan and starts doing it.
    fn start_next_step(&mut self, world: &World) {
        let Some(step) = self.plan.pop_front() else {
            // Nothing left to do: make a new plan, after a moment's thought.
            self.plan = self.mind.decide(world, self.perch, self.position).into();
            let thinking = random_between(0.0, 0.25);
            self.start(Action::Stand { seconds: thinking });
            return;
        };

        match step {
            Step::MoveTo { x, speed } => {
                if (x - self.position.x).abs() > 3.0 {
                    self.facing = (x - self.position.x).signum();
                    self.start(Action::Move { x, speed });
                }
            }
            Step::Face(direction) => self.facing = direction,
            Step::Jump(leap) => {
                // On a wall he only turns around when he lets go.
                if !self.on_wall {
                    self.face_landing(world, leap);
                }
                let seconds = if self.on_wall {
                    // He looks back over his shoulder before he lets go.
                    0.6
                } else if leap.standing {
                    0.42
                } else {
                    self.wind_up_time()
                };
                self.start(Action::WindUp { leap, seconds });
            }
            Step::ClimbTo(to_y) => self.start(Action::Climb { to_y }),
            Step::PullUp { to } => {
                self.edge_y = world.perches[to].first.y;
                let seconds = 1.4 - 0.6 * self.mind.energy;
                self.start(Action::PullUp {
                    to,
                    from: self.position,
                    seconds,
                });
            }
            Step::LowerDown { to, hang } => {
                self.edge_y = self.position.y;
                self.velocity = Vec2::ZERO;
                self.start(Action::LowerDown {
                    to,
                    hang,
                    seconds: 1.0,
                });
            }
            Step::LetGo(leap) => {
                self.on_wall = false;
                self.grabs_next = false;
                self.velocity = Vec2::ZERO;
                let seconds = (2.0 * (leap.land.y - self.position.y) / GRAVITY).sqrt();
                self.start(Action::Fly { leap, seconds });
            }
            Step::Shoot { hook } => {
                self.rope = Some(Rope { hook, flown: 0.0 });
                self.start(Action::Shoot {
                    hook,
                    seconds: 0.55,
                });
            }
            Step::Swing(swing, leap) => {
                self.rope_angle = swing.start_angle;
                self.start(Action::Swing { swing, leap });
            }
            Step::Haul { to, hang } => {
                let from = self.position;
                let seconds = 0.4 + from.distance(hang) / 330.0;
                self.start(Action::Haul {
                    to,
                    from,
                    hang,
                    seconds,
                });
            }
            Step::Rappel(leap) => {
                self.on_wall = false;
                self.velocity = Vec2::ZERO;
                self.start(Action::Rappel { leap });
            }
            Step::Roll => self.start_roll(world),
            Step::Act(gesture, seconds) => self.start(Action::Act(gesture, seconds)),
        }
    }

    fn start(&mut self, action: Action) {
        self.action = action;
        self.action_time = 0.0;
        // Keep the difference between the old pose and the new one, and let it fade.
        self.leftover = self.pose.plus(Pose::of(self), -1.0);
        // A whole turn looks the same as no turn, so don't unwind it after a roll.
        self.leftover.spin -= TAU * (self.leftover.spin / TAU).round();
    }

    fn move_towards(&mut self, x: f32, speed: f32, dt: f32) -> bool {
        let distance = (x - self.position.x) * self.facing;
        let forward_speed = self.velocity.x * self.facing;
        let runs_through = self.keeps_speed_at(x);
        let speed = speed + (CRAWL_SPEED - speed).min(0.0) * self.low;

        let wanted = if runs_through {
            speed
        } else {
            // The fastest speed he can still stop from in time.
            speed.min((2.0 * 0.7 * BRAKING * distance.max(0.0)).sqrt())
        };
        let change = if wanted > forward_speed {
            ACCELERATION
        } else {
            BRAKING
        };
        self.velocity.x = self.facing * approach(forward_speed, wanted, change * dt);
        self.position.x += self.velocity.x * dt;

        // Before a running jump he has to start winding up a little early.
        let early = if runs_through {
            forward_speed * self.wind_up_time()
        } else {
            1.5
        };
        distance <= early.max(1.5)
    }

    /// He only brakes when the next step isn't a jump or a roll in the same direction.
    fn keeps_speed_at(&self, x: f32) -> bool {
        match self.plan.front() {
            Some(Step::Jump(leap)) if leap.standing => false,
            Some(Step::Jump(leap)) => (leap.land.x - x) * self.facing > 0.0,
            Some(Step::Roll) => true,
            _ => false,
        }
    }

    /// A standing jump needs a deep crouch, a running jump only a quick dip.
    fn wind_up_time(&self) -> f32 {
        if self.velocity.x.abs() > 100.0 {
            0.1
        } else {
            0.3
        }
    }

    fn face_landing(&mut self, world: &World, leap: Leap) {
        let distance = leap.land.x - self.position.x;
        if let Surface::Wall(facing) = world.perches[leap.to].surface {
            self.facing = facing;
        } else if distance.abs() > 3.0 {
            self.facing = distance.signum();
        }
    }

    fn take_off(&mut self, world: &World, mut leap: Leap) {
        self.face_landing(world, leap);
        self.on_wall = false;
        self.grabs_next = !world.perches[leap.to].is_top();
        let (velocity, mut seconds) = launch(self.position, leap.land);
        self.velocity = velocity;
        let on_the_spot = leap.to == self.perch;
        if on_the_spot {
            // Vary the height, go higher for a flip, but don't hit a ceiling.
            let wanted = if leap.flip {
                42.0
            } else {
                random_between(6.0, 24.0)
            };
            let room = world.headroom(self.position) - STANDING_ROOM;
            let height = room.clamp(2.0, wanted);
            self.velocity = vec2(0.0, -(2.0 * GRAVITY * height).sqrt());
            seconds = -2.0 * self.velocity.y / GRAVITY;
            if height < 36.0 {
                leap.flip = false;
            }
        }
        self.mind.spend(0.02);
        self.start(Action::Fly { leap, seconds });
    }

    fn touch_down(&mut self, world: &World, leap: Leap) {
        let impact = self.velocity.y;
        self.position.y = leap.land.y;
        self.velocity.y = 0.0;
        if world.perches[leap.to].is_top() {
            self.arrive_on(leap.to);
            self.land(world, leap.landing, impact);
        } else {
            self.grab(world, leap.to, leap.land);
        }
    }

    /// Holds on to a wall, and carries on from there.
    fn grab(&mut self, world: &World, wall: usize, place: Pos2) {
        self.position = place;
        self.velocity = Vec2::ZERO;
        self.on_wall = true;
        self.arrive_on(wall);
        self.start_next_step(world);
    }

    fn arrive_on(&mut self, perch: usize) {
        self.perch = perch;
        self.mind.arrived_at(perch);
    }

    /// Follows the arc of the rope, and lets go at the right moment.
    fn swing(&mut self, swing: Swing, leap: Leap, dt: f32) {
        let turning = swing.direction() * swing.speed_at(self.rope_angle) / swing.length;
        self.rope_angle += turning * dt;
        self.position = swing.hands_at(self.rope_angle) + vec2(0.0, GRIP_HEIGHT);
        self.velocity = swing.velocity_at(self.rope_angle);
        if (self.rope_angle - swing.release_angle) * swing.direction() >= 0.0 {
            self.mind.spend(0.02);
            self.grabs_next = false;
            self.start(Action::Fly { leap, seconds: 0.6 });
        }
    }

    /// The hook flies out while he aims, and comes back when he is done with it.
    fn update_rope(&mut self, dt: f32) {
        let in_use = matches!(
            self.action,
            Action::Shoot { .. }
                | Action::Swing { .. }
                | Action::Haul { .. }
                | Action::Rappel { .. }
        );
        let Some(rope) = &mut self.rope else {
            return;
        };
        let aiming = matches!(self.action, Action::Shoot { .. }) && self.action_time < 0.25;
        if !aiming {
            rope.flown = approach(rope.flown, if in_use { 1.0 } else { 0.0 }, 5.0 * dt);
        }
        if !in_use && rope.flown <= 0.0 {
            self.rope = None;
        }
    }

    /// Ducks when the ceiling is low, a little before he gets there.
    fn update_low(&mut self, dt: f32, world: &World) {
        let y = world.perches[self.perch].first.y;
        let ahead = self.facing * (15.0 + 0.3 * self.velocity.x.abs());
        let room_at = |x: f32| world.headroom(pos2(self.position.x + x, y));
        let room = room_at(ahead)
            .min(room_at(0.0))
            .min(room_at(-18.0 * self.facing));
        let on_top = !self.on_wall && world.perches[self.perch].is_top();
        let wanted = if on_top {
            ((STANDING_ROOM - room) / 25.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.low = approach(self.low, wanted, 4.0 * dt);
    }

    /// Heaves himself up first, and then forward over the edge. Returns true when
    /// he stands on top.
    fn pull_up(&mut self, world: &World, to: usize, from: Pos2, progress: f32) -> bool {
        let top = world.perches[to].first.y;
        self.position = self.over_the_edge(from, top, progress);
        if progress < 1.0 {
            return false;
        }
        self.on_wall = false;
        self.velocity = Vec2::ZERO;
        self.position.y = world.perches[to].first.y;
        self.arrive_on(to);
        self.mind.spend(0.02);
        true
    }

    /// Where the wall in front of him ends. The sides of the screen go all the way.
    fn wall_bottom(&self, world: &World) -> f32 {
        let hands = self.position + vec2(self.facing * (WALL_GAP + 3.0), 6.0 - HAND_HEIGHT);
        let wall = world.boxes.iter().find(|b| b.contains(hands));
        wall.map_or(world.size.y, |b| b.bottom())
    }

    /// Between hanging from an edge (0.0) and standing on top (1.0): first up, and
    /// then forward.
    fn over_the_edge(&self, hang: Pos2, top: f32, progress: f32) -> Pos2 {
        let up = ease(progress / 0.75);
        let over = ease((progress - 0.35) / 0.65);
        hang + vec2(self.facing * over * (WALL_GAP + 12.0), -up * (hang.y - top))
    }

    fn land(&mut self, world: &World, landing: Landing, impact: f32) {
        if landing == Landing::Roll && self.has_room_to_roll(world) {
            return self.start_roll(world);
        }
        let depth = (impact / 620.0).clamp(0.2, 1.0);
        let seconds = if landing == Landing::Stick {
            self.velocity.x *= 0.15;
            0.3 + 0.25 * depth
        } else {
            0.12 + 0.25 * depth
        };
        self.start(Action::Land {
            landing,
            depth,
            seconds,
        });
    }

    fn has_room_to_roll(&self, world: &World) -> bool {
        let ground = &world.perches[self.perch];
        let end = self.position.x + self.facing * (ROLL_DISTANCE + 10.0);
        let on_ground = end > ground.first.x && end < ground.last.x;
        on_ground && world.headroom(pos2(end, ground.first.y)) > STANDING_ROOM
    }

    fn start_roll(&mut self, world: &World) {
        if !self.has_room_to_roll(world) {
            // No room this way. Turn round if he is still, or let it go.
            if self.velocity.x.abs() > 20.0 {
                return;
            }
            self.facing = -self.facing;
            if !self.has_room_to_roll(world) {
                return;
            }
        }
        let speed = self.velocity.x.abs().clamp(140.0, 200.0);
        self.velocity.x = self.facing * speed;
        self.mind.spend(0.015);
        self.start(Action::Roll {
            seconds: ROLL_DISTANCE / speed,
        });
    }

    fn stay_on_top(&mut self, world: &World) {
        // While he climbs over an edge he is between two perches.
        if matches!(
            self.action,
            Action::PullUp { .. } | Action::LowerDown { .. }
        ) {
            return;
        }
        let ground = &world.perches[self.perch];
        self.position.x = self.position.x.clamp(ground.first.x, ground.last.x);
    }

    fn update_feelings(&mut self, dt: f32) {
        let resting = matches!(self.action, Action::Act(gesture, _) if gesture.is_restful());
        let effort = if self.on_wall {
            0.6
        } else {
            (self.velocity.x.abs() / 290.0).min(1.0)
        };
        self.mind.feel(dt, effort, resting);
    }

    /// The small things that never stop: breathing, blinking, turning, swaying.
    fn update_details(&mut self, dt: f32, speed_before: f32) {
        let breaths_per_second = 0.25 + 1.3 * self.mind.breathless;
        self.breath = (self.breath + breaths_per_second * dt) % 1.0;

        self.next_blink -= dt;
        if self.next_blink < -0.12 {
            // Mostly a few seconds apart, but sometimes a quick double blink.
            let double = fastrand::f32() < 0.15;
            self.next_blink = if double {
                0.12
            } else {
                random_between(1.5, 5.5)
            };
        }
        let napping = matches!(self.action, Action::Act(Gesture::Nap, _));
        self.eyes_closed = napping || self.next_blink < 0.0;

        // In the air his whole body has to turn, which takes a little longer.
        let in_the_air = matches!(self.action, Action::Fly { .. });
        let turning_speed = if in_the_air { 6.5 } else { 11.0 };
        self.turn = approach(self.turn, self.facing, turning_speed * dt);

        let on_foot = matches!(self.action, Action::Move { .. } | Action::Stand { .. });
        let push = (self.velocity.x - speed_before) / dt * self.facing;
        let wanted_sway = if on_foot {
            (push / 2600.0).clamp(-0.38, 0.3)
        } else {
            0.0
        };
        self.sway += (wanted_sway - self.sway) * fade(10.0, dt);

        let speed = self.velocity.x.abs();
        let strides_per_second = if self.on_wall {
            -self.velocity.y / CLIMB_STRIDE
        } else {
            speed / (stride_length(speed) * (1.0 - self.low) + CRAWL_STRIDE * self.low)
        };
        self.stride = (self.stride + strides_per_second * dt).rem_euclid(1.0);
    }

    fn update_pose(&mut self, dt: f32) {
        self.leftover = self.leftover.plus(self.leftover, -fade(13.0, dt));
        self.pose = Pose::of(self).plus(self.leftover, 1.0);
    }
}

/// Moves `value` towards `target`, but by no more than `most`.
fn approach(value: f32, target: f32, most: f32) -> f32 {
    value + (target - value).clamp(-most, most)
}

/// How much of a gap to close this frame, so motion looks the same at any frame rate.
fn fade(speed: f32, dt: f32) -> f32 {
    1.0 - (-speed * dt).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets Run live for half an hour, much faster than real time.
    #[test]
    fn a_long_life_is_varied_and_stays_in_the_world() {
        fastrand::seed(7);
        let world = World::busy_screen(vec2(3024.0, 1770.0));
        let mut run = Run::new(&world, 0.3);
        let mut visited = vec![false; world.perches.len()];
        let (mut moving, mut climbing, mut resting, mut frames) = (0, 0, 0, 0);

        for _ in 0..30 * 60 * 120 {
            run.update(1.0 / 120.0, &world);
            assert!(run.position.x > 0.0 && run.position.x < world.size.x);
            assert!(run.position.y > 0.0 && run.position.y < world.size.y);
            assert!(run.scarf.longest_link() < 6.0, "the scarf must not stretch");
            assert!(run.velocity.y < 480.0, "falling this fast would hurt");

            visited[run.perch] = true;
            frames += 1;
            match run.action {
                Action::Act(gesture, _) if gesture.is_restful() => resting += 1,
                Action::Climb { .. } | Action::PullUp { .. } => climbing += 1,
                Action::Act(..) | Action::Stand { .. } => {}
                _ => moving += 1,
            }
        }

        let seen = visited.iter().filter(|seen| **seen).count();
        let share = |count: i32| count as f32 / frames as f32;
        println!(
            "saw {seen} of {}, moving {:.2}, climbing {:.2}, resting {:.2}",
            visited.len(),
            share(moving),
            share(climbing),
            share(resting)
        );
        assert!(seen > world.boxes.len(), "he should get around");
        assert!(share(moving) > 0.35, "he is restless");
        assert!(share(resting) > 0.05, "but not tireless");
    }
}
