//! Run himself: his body, and how it carries out the plans his mind makes.

use crate::mind::{Gesture, Leap, Mind, Onto, Step};
use crate::parkour::Landing;
use crate::pose::{CLIMB_STRIDE, Pose, Skeleton, smooth as ease, stride_length};
use crate::scarf::Scarf;
use crate::world::{GRAVITY, HAND_HEIGHT, WALL_GAP, World, launch, random_between};
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const ACCELERATION: f32 = 750.0;
const BRAKING: f32 = 950.0;
const ROLL_DISTANCE: f32 = 92.0;
const CLIMB_SPEED: f32 = 95.0;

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
        hang: Pos2,
        seconds: f32,
    },
    PullUp {
        onto: usize,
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

pub struct Run {
    /// The point on the ground between his feet.
    pub position: Pos2,
    pub velocity: Vec2,
    /// 1.0 when he faces right, -1.0 when he faces left.
    pub facing: f32,
    /// Follows `facing` smoothly, so that he visibly turns around.
    pub turn: f32,
    /// The box he stands on, or stood on last.
    pub on_box: usize,
    /// True while he hangs on a wall instead of standing.
    pub on_wall: bool,
    /// How far below his feet the wall ends. Negative when his feet dangle.
    pub wall_below: f32,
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
        let position = pos2(200.0, world.boxes[0].top());
        Self {
            position,
            velocity: Vec2::ZERO,
            facing: 1.0,
            turn: 1.0,
            on_box: 0,
            on_wall: false,
            wall_below: 0.0,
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
        let in_the_air = matches!(self.action, Action::Fly { .. });
        if self.on_wall {
            self.wall_below = self.wall_bottom(world) - self.position.y;
        } else if !in_the_air {
            self.stay_on_box(world);
        }

        self.update_feelings(dt);
        self.update_details(dt, speed_before);
        self.update_pose(dt);
        // In the air or on a wall there is no floor for the scarf to rest on.
        let floor = if in_the_air || self.on_wall {
            f32::INFINITY
        } else {
            world.boxes[self.on_box].top()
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
                self.velocity.y = -CLIMB_SPEED * surge * (0.6 + 0.5 * self.mind.energy);
                self.position.y = (self.position.y + self.velocity.y * dt).max(to_y);
                self.position.y <= to_y
            }
            Action::PullUp {
                onto,
                from,
                seconds,
            } => self.pull_up(world, onto, from, self.action_time / seconds),
            Action::Roll { seconds } => {
                self.position.x += self.velocity.x * dt;
                self.action_time >= seconds
            }
            Action::LowerDown { hang, seconds } => {
                let progress = self.action_time / seconds;
                self.position = self.over_the_edge(hang, 1.0 - progress);
                self.on_wall = progress >= 1.0;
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
            self.plan = self.mind.decide(world, self.on_box, self.position).into();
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
                    self.face_landing(leap);
                }
                let seconds = if leap.standing {
                    0.42
                } else {
                    self.wind_up_time()
                };
                self.start(Action::WindUp { leap, seconds });
            }
            Step::ClimbTo(to_y) => self.start(Action::Climb { to_y }),
            Step::PullUp { onto } => {
                let seconds = 1.4 - 0.6 * self.mind.energy;
                self.start(Action::PullUp {
                    onto,
                    from: self.position,
                    seconds,
                });
            }
            Step::LowerDown { hang } => self.start(Action::LowerDown { hang, seconds: 0.9 }),
            Step::LetGo(leap) => {
                self.on_wall = false;
                self.velocity = Vec2::ZERO;
                let seconds = (2.0 * (leap.land.y - self.position.y) / GRAVITY).sqrt();
                self.start(Action::Fly { leap, seconds });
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

    fn face_landing(&mut self, leap: Leap) {
        let distance = leap.land.x - self.position.x;
        if let Onto::Wall(side) = leap.onto {
            self.facing = side;
        } else if distance.abs() > 3.0 {
            self.facing = distance.signum();
        }
    }

    fn take_off(&mut self, world: &World, leap: Leap) {
        self.face_landing(leap);
        self.on_wall = false;
        let (velocity, mut seconds) = launch(self.position, leap.land);
        self.velocity = velocity;
        let on_the_spot = matches!(leap.onto, Onto::Box(number) if number == self.on_box);
        if on_the_spot {
            // Vary the height, go higher for a flip, but don't hit a ceiling.
            let wanted = if leap.flip {
                62.0
            } else {
                random_between(10.0, 40.0)
            };
            let room = world.space_above(self.position) - 72.0;
            let height = room.clamp(3.0, wanted);
            self.velocity = vec2(0.0, -(2.0 * GRAVITY * height).sqrt());
            seconds = -2.0 * self.velocity.y / GRAVITY;
            if height < 45.0 {
                return self.start(Action::Fly {
                    leap: Leap {
                        flip: false,
                        ..leap
                    },
                    seconds,
                });
            }
        }
        self.mind.spend(0.02);
        self.start(Action::Fly { leap, seconds });
    }

    fn touch_down(&mut self, world: &World, leap: Leap) {
        let impact = self.velocity.y;
        self.position.y = leap.land.y;
        self.velocity.y = 0.0;
        match leap.onto {
            Onto::Wall(_) => {
                self.position.x = leap.land.x;
                self.velocity.x = 0.0;
                self.on_wall = true;
                self.start_next_step(world);
            }
            Onto::Box(number) => {
                self.arrive_on(number);
                self.land(world, leap.landing, impact);
            }
        }
    }

    fn arrive_on(&mut self, number: usize) {
        self.on_box = number;
        self.mind.arrived_at(number);
    }

    /// Heaves himself up first, and then forward over the edge. Returns true when
    /// he stands on top.
    fn pull_up(&mut self, world: &World, onto: usize, from: Pos2, progress: f32) -> bool {
        self.position = self.over_the_edge(from, progress);
        if progress < 1.0 {
            return false;
        }
        self.on_wall = false;
        self.velocity = Vec2::ZERO;
        self.position.y = world.boxes[onto].top();
        self.arrive_on(onto);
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
    fn over_the_edge(&self, hang: Pos2, progress: f32) -> Pos2 {
        let up = ease(progress / 0.75);
        let over = ease((progress - 0.35) / 0.65);
        hang + vec2(self.facing * over * (WALL_GAP + 12.0), -up * HAND_HEIGHT)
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
        let ground = world.boxes[self.on_box];
        let end = self.position.x + self.facing * (ROLL_DISTANCE + 15.0);
        end > ground.left() && end < ground.right()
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

    fn stay_on_box(&mut self, world: &World) {
        let ground = world.boxes[self.on_box];
        self.position.x = self
            .position
            .x
            .clamp(ground.left() + 2.0, ground.right() - 2.0);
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

        self.turn = approach(self.turn, self.facing, 11.0 * dt);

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
            self.velocity.y.abs() / CLIMB_STRIDE
        } else {
            speed / stride_length(speed)
        };
        self.stride = (self.stride + strides_per_second * dt) % 1.0;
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
        let world = World::scattered(vec2(1500.0, 850.0));
        let mut run = Run::new(&world, 0.3);
        let mut visited = vec![false; world.boxes.len()];
        let (mut moving, mut climbing, mut resting, mut frames) = (0, 0, 0, 0);

        for _ in 0..30 * 60 * 120 {
            run.update(1.0 / 120.0, &world);
            assert!(run.position.is_finite());
            assert!(run.scarf.longest_link() < 6.0, "the scarf must not stretch");
            assert!(run.position.x > 0.0 && run.position.x < world.size.x);
            assert!(run.position.y > 0.0 && run.position.y < world.size.y);

            visited[run.on_box] = true;
            frames += 1;
            match run.action {
                Action::Act(gesture, _) if gesture.is_restful() => resting += 1,
                Action::Climb { .. } | Action::PullUp { .. } => climbing += 1,
                Action::Act(..) | Action::Stand { .. } => {}
                _ => moving += 1,
            }
        }

        assert!(visited.iter().all(|seen| *seen), "he should get everywhere");
        let share = |count: i32| count as f32 / frames as f32;
        println!(
            "moving {:.2}, climbing {:.2}, resting {:.2}",
            share(moving),
            share(climbing),
            share(resting)
        );
        assert!(share(climbing) > 0.02, "he should climb now and then");
        assert!(share(moving) > 0.35, "he is restless");
        assert!(share(resting) > 0.1, "but not tireless");
    }
}
