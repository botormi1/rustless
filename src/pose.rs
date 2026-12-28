//! Poses: where each part of Run's body should be, worked out afresh every frame.
//!
//! A pose is measured from the ground between his feet: `x` is forwards and `y` is
//! up. Angles are in radians: 0.0 hangs straight down (arms) or stands straight up
//! (body), and positive leans or reaches forwards.

use crate::mind::{Gesture, Trick};
use crate::parkour::Landing;
use crate::recorded;
use crate::rope::GRIP_HEIGHT;
use crate::run::{Action, Run, TIME_TO_THROW};
use crate::world::{BAR_HEIGHT, WALL_GAP};
use eframe::egui::{Pos2, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

const TORSO: f32 = 20.0;
const HALF_LEG: f32 = 15.0;
const HALF_ARM: f32 = 12.5;
/// Rolls and flips turn around this height.
const MIDDLE: f32 = 18.0;
/// From the top of his body to the middle of his head, and how big his head is.
const NECK: f32 = 12.0;
pub const HEAD_RADIUS: f32 = 10.5;
/// How far he climbs with one reach of each hand.
pub const CLIMB_STRIDE: f32 = 70.0;
pub const CRAWL_STRIDE: f32 = 34.0;
pub const BAR_STRIDE: f32 = 48.0;

#[derive(Clone, Copy, Default)]
pub struct Arm {
    pub shoulder: f32,
    pub elbow: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Pose {
    pub hip: Vec2,
    pub lean: f32,
    pub nod: f32,
    /// Where he looks: 1.0 is ahead, -1.0 is over his shoulder.
    pub look: f32,
    /// Turning head over heels, or with the rope he hangs on.
    pub spin: f32,
    /// The height that he spins around.
    pub pivot: f32,
    pub near_foot: Vec2,
    pub far_foot: Vec2,
    pub near_arm: Arm,
    pub far_arm: Arm,
}

/// The finished figure, as points on the screen.
pub struct Skeleton {
    /// The way his face points. Its length is always 1.0.
    pub ahead: Vec2,
    pub head: Pos2,
    pub eye: Pos2,
    pub neck: Pos2,
    pub hip: Pos2,
    /// Hip, knee, foot.
    pub near_leg: [Pos2; 3],
    pub far_leg: [Pos2; 3],
    /// Shoulder, elbow, hand.
    pub near_arm: [Pos2; 3],
    pub far_arm: [Pos2; 3],
}

impl Pose {
    /// The pose that belongs to what Run is doing at this moment.
    pub fn of(run: &Run) -> Pose {
        let time = run.action_time;
        let mut pose = match run.action {
            Action::Stand { .. } => standing(),
            Action::Move { .. } => striding(run.stride, run.velocity.x.abs()),
            Action::WindUp { seconds, .. } if run.on_wall => ready_to_leave(time / seconds, run),
            Action::WindUp { seconds, .. } => winding_up(time / seconds),
            Action::Fly { leap, seconds } => {
                if run.grabs_next {
                    reaching(time / seconds)
                } else {
                    flying(run.velocity.y, time / seconds, leap.trick)
                }
            }
            Action::FlyToRope { swing, .. } => shooting(run, swing.hook, time / swing.catch_time),
            Action::Swing { .. } => swinging(run),
            Action::ThrowRope { hang, .. } => Pose {
                hip: standing().hip,
                near_foot: standing().near_foot,
                far_foot: standing().far_foot,
                ..shooting(run, hang, (time / TIME_TO_THROW).min(1.0))
            },
            Action::Cross { .. } => crossing(run.stride),
            Action::Reach { seconds, .. } => {
                let crouch = run.time_to_crouch();
                if time < crouch {
                    winding_up(time / crouch)
                } else {
                    let progress = (time - crouch) / (seconds - crouch);
                    Pose::between(tucked_reach(), crossing(0.25), smooth(progress))
                }
            }
            Action::Climb { .. } => climbing(run.stride, run.wall_below),
            Action::PullUp { from, seconds, .. } => {
                over_an_edge(run, from, struggle(time / seconds, run.mind.energy))
            }
            Action::LowerDown { hang, seconds, .. } => {
                over_an_edge(run, hang, 1.0 - time / seconds)
            }
            Action::Land {
                landing: Landing::Stick,
                depth,
                seconds,
            } => sticking(depth, time, seconds),
            Action::Land { depth, seconds, .. } => landing(depth, time / seconds),
            Action::Trick { trick, seconds } => match trick {
                Trick::Cartwheel => wheeling(time / seconds, 0.45, 0.0),
                Trick::Handspring => wheeling(time / seconds, 0.12, 9.0),
                _ => rolling(time / seconds),
            },
            Action::Act(gesture, seconds) => acting(gesture, time, seconds),
        };
        // Under a low ceiling he slides if he is fast enough. Otherwise he crawls.
        let crawl = run.low * share_of_crawling(run);
        let low = Pose::between(crawling(run.stride), sliding(), smooth(run.slide));
        pose = Pose::between(pose, low, smooth(crawl));
        // Under a very low one he lies flat and wriggles through.
        pose = Pose::between(pose, squeezing(run.stride), smooth(crawl * run.flat));
        if crawl > 0.0 {
            pose = pose.out_of_the_ground();
        }
        pose.lean += run.sway * (1.0 - crawl);
        // His eyes are already on the next target.
        pose.nod -= run.gaze;
        pose.breathe(run);
        pose
    }

    /// Breathing lifts the chest and shoulders, more when he is out of breath.
    fn breathe(&mut self, run: &Run) {
        let depth = 0.25 + run.mind.breathless;
        let breath = (run.breath * TAU).sin() * depth;
        self.hip.y += 0.7 * breath;
        self.lean -= 0.035 * breath;
        self.near_arm.shoulder += 0.06 * breath;
        self.far_arm.shoulder += 0.06 * breath;
        // Tired shoulders droop.
        let tired = 1.0 - run.mind.energy;
        self.lean += 0.12 * tired * tired;
        self.nod += 0.2 * tired * tired;
    }

    /// Adds `amount` of another pose to this one.
    pub fn plus(self, other: Pose, amount: f32) -> Pose {
        let add_arm = |a: Arm, b: Arm| Arm {
            shoulder: a.shoulder + b.shoulder * amount,
            elbow: a.elbow + b.elbow * amount,
        };
        Pose {
            hip: self.hip + other.hip * amount,
            lean: self.lean + other.lean * amount,
            nod: self.nod + other.nod * amount,
            look: self.look + other.look * amount,
            spin: self.spin + other.spin * amount,
            pivot: self.pivot + other.pivot * amount,
            near_foot: self.near_foot + other.near_foot * amount,
            far_foot: self.far_foot + other.far_foot * amount,
            near_arm: add_arm(self.near_arm, other.near_arm),
            far_arm: add_arm(self.far_arm, other.far_arm),
        }
    }

    /// A pose part of the way from one to another.
    fn between(from: Pose, to: Pose, amount: f32) -> Pose {
        from.plus(to.minus(from), amount)
    }

    /// What has to be added to `other` to get this pose. An arm that goes from one to
    /// the other always takes the shortest way round.
    pub fn minus(self, other: Pose) -> Pose {
        let mut difference = self.plus(other, -1.0);
        for arm in [&mut difference.near_arm, &mut difference.far_arm] {
            arm.shoulder -= TAU * (arm.shoulder / TAU).round();
        }
        difference
    }

    fn raised(mut self, by: f32) -> Pose {
        for height in [
            &mut self.hip.y,
            &mut self.near_foot.y,
            &mut self.far_foot.y,
            &mut self.pivot,
        ] {
            *height += by;
        }
        self
    }

    /// Lifts or lowers the whole figure until its lowest part touches the ground.
    fn on_the_ground(self) -> Pose {
        self.raised(self.depth_in_the_ground())
    }

    /// Lifts him only if a part of him is in the ground.
    pub fn out_of_the_ground(self) -> Pose {
        self.raised(self.depth_in_the_ground().max(0.0))
    }

    /// How far his lowest part is below the ground, or above it if this is negative.
    fn depth_in_the_ground(&self) -> f32 {
        let body = self.skeleton(Pos2::ZERO, 1.0);
        let limbs = [body.near_leg, body.far_leg, body.near_arm, body.far_arm];
        let lowest = limbs.as_flattened().iter().map(|point| point.y);
        lowest.fold(body.head.y + HEAD_RADIUS, f32::max)
    }

    /// Turns the pose into points on the screen.
    pub fn skeleton(&self, feet: Pos2, turn: f32) -> Skeleton {
        let place = |point: Vec2| {
            let centre = vec2(0.0, self.pivot);
            let point = centre + rotate_forwards(point - centre, self.spin);
            pos2(feet.x + point.x * turn, feet.y - point.y)
        };

        let shoulder = self.hip + upwards(self.lean) * TORSO;
        let head = shoulder + upwards(self.lean * 0.6 + self.nod) * NECK;
        let eye = head + rotate_forwards(vec2(4.0 * self.look, -0.5), self.nod);

        let arm = |arm: Arm| {
            let elbow = shoulder - upwards(-arm.shoulder) * HALF_ARM;
            let hand = elbow - upwards(-arm.shoulder - arm.elbow) * HALF_ARM;
            [place(shoulder), place(elbow), place(hand)]
        };
        let leg = |foot: Vec2| {
            let (knee, foot) = bend_leg(self.hip, foot);
            [place(self.hip), place(knee), place(foot)]
        };

        let ahead = rotate_forwards(vec2(1.0, 0.0), self.lean * 0.6 + self.nod + self.spin);
        Skeleton {
            ahead: vec2(ahead.x * turn.signum(), -ahead.y),
            head: place(head),
            eye: place(eye),
            neck: place(shoulder + upwards(self.lean) * 2.0),
            hip: place(self.hip),
            near_leg: leg(self.near_foot),
            far_leg: leg(self.far_foot),
            near_arm: arm(self.near_arm),
            far_arm: arm(self.far_arm),
        }
    }
}

/// How much ground a pair of steps covers. Matching this to the speed is what
/// keeps his feet from sliding.
pub fn stride_length(speed: f32) -> f32 {
    mix(46.0, 118.0, hurry(speed))
}

/// 0.0 for a slow walk, 1.0 for a sprint.
fn hurry(speed: f32) -> f32 {
    ((speed - 40.0) / 250.0).clamp(0.0, 1.0)
}

fn standing() -> Pose {
    Pose {
        hip: vec2(0.0, 29.2),
        lean: 0.03,
        look: 1.0,
        near_foot: vec2(4.5, 0.0),
        far_foot: vec2(-4.5, 0.0),
        near_arm: Arm {
            shoulder: -0.08,
            elbow: 0.25,
        },
        far_arm: Arm {
            shoulder: 0.12,
            elbow: 0.25,
        },
        ..Pose::default()
    }
}

/// Walking and running, as real people do it, and everything in between.
fn striding(stride: f32, speed: f32) -> Pose {
    let mut run = recorded::RUN.at_phase(stride);
    // The recorded runner is only jogging, so give him longer strides and more lean.
    run.near_foot.x = 1.35 * run.near_foot.x + 3.0;
    run.far_foot.x = 1.35 * run.far_foot.x + 3.0;
    run.lean += 0.14;
    let mut walk = recorded::WALK.at_phase(stride);
    walk.lean += 0.1;
    Pose::between(walk, run, smooth(hurry(speed) * 1.3))
}

/// Anticipation: he sinks and swings his arms back before he jumps.
fn winding_up(progress: f32) -> Pose {
    let crouch = Pose {
        hip: vec2(-4.0, 17.0),
        lean: 0.65,
        nod: -0.35,
        look: 1.0,
        near_foot: vec2(3.5, 0.0),
        far_foot: vec2(-4.5, 0.0),
        near_arm: Arm {
            shoulder: -1.3,
            elbow: 0.2,
        },
        far_arm: Arm {
            shoulder: -1.0,
            elbow: 0.2,
        },
        ..Pose::default()
    };
    Pose::between(standing(), crouch, smooth(progress))
}

fn flying(fall_speed: f32, progress: f32, trick: Option<Trick>) -> Pose {
    let rising = Pose {
        hip: vec2(0.0, 30.0),
        lean: 0.2,
        nod: -0.2,
        look: 1.0,
        near_foot: vec2(9.0, 13.0),
        far_foot: vec2(-11.0, 3.0),
        near_arm: Arm {
            shoulder: -0.9,
            elbow: 0.7,
        },
        far_arm: Arm {
            shoulder: 2.3,
            elbow: 0.3,
        },
        ..Pose::default()
    };
    // Small circles with the arms keep his balance on the way down.
    let wobble = (progress * 14.0).sin() * 0.25;
    let falling = Pose {
        hip: vec2(-1.0, 28.0),
        lean: 0.1,
        nod: 0.25,
        look: 1.0,
        near_foot: vec2(7.0, 1.5),
        far_foot: vec2(-3.0, 4.0),
        near_arm: Arm {
            shoulder: -1.7 + wobble,
            elbow: 0.2,
        },
        far_arm: Arm {
            shoulder: 1.8 + wobble,
            elbow: 0.3,
        },
        ..Pose::default()
    };
    let pose = Pose::between(rising, falling, smooth((fall_speed + 220.0) / 440.0));
    let direction = match trick {
        Some(Trick::FrontFlip) => 1.0,
        Some(Trick::BackFlip) => -1.0,
        Some(Trick::Twist) => {
            // Arms and legs close to the body make him turn faster.
            let narrow = smooth((progress * PI).sin() * 1.8);
            return Pose::between(pose, pencil(), narrow);
        }
        _ => return pose,
    };
    // Tuck in the middle of the flight and open up again to land.
    let tuck = smooth((progress * PI).sin() * 1.6);
    let mut pose = Pose::between(pose, tucked(), tuck);
    pose.pivot = MIDDLE;
    pose.spin = direction * TAU * smooth(progress * 1.12 - 0.06);
    pose
}

/// Flying towards a wall with both hands out to grab it.
fn reaching(progress: f32) -> Pose {
    let stretched = Pose {
        hip: vec2(-3.0, 28.0),
        lean: 0.15,
        nod: -0.3,
        look: 1.0,
        near_foot: vec2(5.0, 9.0),
        far_foot: vec2(-9.0, 0.0),
        near_arm: Arm {
            shoulder: 2.2,
            elbow: 0.3,
        },
        far_arm: Arm {
            shoulder: 2.6,
            elbow: 0.2,
        },
        ..Pose::default()
    };
    Pose::between(winding_up(1.0), stretched, smooth(progress * 2.5))
}

/// Hand over hand up a wall. Each hand and foot holds still on the wall while his
/// body rises past it, and then reaches up for the next hold.
fn climbing(stride: f32, wall_below: f32) -> Pose {
    // `holding` is the share of a stride that a hand or foot stays on the wall.
    let limb = |phase: f32, highest: f32, holding: f32| {
        let phase = phase.rem_euclid(1.0);
        let lowest = highest - holding * CLIMB_STRIDE;
        if phase < holding {
            vec2(WALL_GAP - 2.0, mix(highest, lowest, phase / holding))
        } else {
            let reach = (phase - holding) / (1.0 - holding);
            let off_the_wall = 5.0 * (PI * reach).sin();
            vec2(
                WALL_GAP - 2.0 - off_the_wall,
                mix(lowest, highest, smooth(reach)),
            )
        }
    };

    // His body stretches up after each reaching hand and leans from side to side.
    let sway = (stride * TAU).sin();
    let stretch = (stride * 2.0 * TAU).cos();
    let hip = vec2(-2.0 - 1.5 * stretch, 25.0 + 1.5 * stretch);
    let lean = 0.12 + 0.06 * sway;
    // Where the wall has ended, his legs dangle and swing instead.
    let has_foothold = smooth((wall_below + 14.0) / 16.0);
    let foot =
        |phase: f32, dangling: Vec2| dangling + (limb(phase, 22.0, 0.36) - dangling) * has_foothold;

    Pose {
        hip,
        lean,
        nod: -0.35,
        look: 1.0,
        near_foot: foot(stride + 0.4, vec2(-1.0 + 5.0 * sway, -3.0)),
        far_foot: foot(stride + 0.9, vec2(-3.0 - 4.0 * sway, -2.0)),
        near_arm: arm_to(hip, lean, limb(stride, 68.0, 0.56)),
        far_arm: arm_to(hip, lean, limb(stride + 0.5, 68.0, 0.56)),
        ..Pose::default()
    }
}

/// On hands and knees, with opposite hand and knee moving together.
/// Hand over hand along a bar, with his whole body swinging below.
fn crossing(stride: f32) -> Pose {
    const REACH: f32 = BAR_STRIDE / 4.0;
    // Each hand holds on for half of the time, and then it swings ahead below the bar.
    let hand = |phase: f32| {
        let phase = phase.rem_euclid(1.0);
        if phase < 0.5 {
            vec2(mix(REACH, -REACH, phase * 2.0), BAR_HEIGHT)
        } else {
            let part = phase * 2.0 - 1.0;
            let below = 9.0 * (PI * part).sin();
            vec2(mix(-REACH, REACH, smooth(part)), BAR_HEIGHT - below)
        }
    };
    // Below the hand that holds him he hangs lowest, like a pendulum.
    let from_hand = REACH * (1.0 - (stride * 2.0).fract() * 2.0);
    let arm = (24.6_f32.powi(2) - from_hand.powi(2)).sqrt();
    let hip = vec2(0.0, BAR_HEIGHT - arm - TORSO);
    let swing = (stride * 2.0 * TAU).sin();
    let step = (stride * TAU).sin();
    Pose {
        hip,
        // Tilting his head keeps it clear of the bar.
        nod: 0.5,
        look: 1.0,
        near_foot: vec2(-3.0 + 5.0 * swing + 5.0 * step, hip.y - 26.0),
        far_foot: vec2(-3.0 + 5.0 * swing - 5.0 * step, hip.y - 24.0),
        near_arm: arm_to(hip, 0.0, hand(stride)),
        far_arm: arm_to(hip, 0.0, hand(stride + 0.5)),
        ..Pose::default()
    }
}

/// On his way to the bar, with one hand already up.
fn tucked_reach() -> Pose {
    Pose {
        near_foot: vec2(6.0, 8.0),
        far_foot: vec2(-6.0, 2.0),
        ..crossing(0.4)
    }
}

fn crawling(stride: f32) -> Pose {
    let swing = (stride * TAU).sin();
    let lift = |phase: f32| (phase * TAU).cos().max(0.0) * 2.5;
    let hip = vec2(-10.0, 15.5 + 0.6 * (stride * 2.0 * TAU).sin());
    let lean = 1.42;
    Pose {
        hip,
        lean,
        nod: 0.35 + 0.05 * swing,
        look: 1.0,
        near_foot: vec2(-25.0 + 6.0 * swing, 1.5 + lift(stride)),
        far_foot: vec2(-25.0 - 6.0 * swing, 1.5 + lift(stride + 0.5)),
        near_arm: arm_to(hip, lean, vec2(12.0 - 7.0 * swing, lift(stride + 0.5))),
        far_arm: arm_to(hip, lean, vec2(12.0 + 7.0 * swing, lift(stride))),
        ..Pose::default()
    }
}

/// Flat on his belly. One arm reaches out and pulls, and his hip wriggles after it.
fn squeezing(stride: f32) -> Pose {
    let pull = (stride * TAU).sin();
    let wriggle = (stride * 2.0 * TAU).sin();
    let hip = vec2(-9.0 + 1.5 * wriggle, 5.0 + 1.2 * wriggle.max(0.0));
    let lean = 1.62 - 0.05 * wriggle;
    Pose {
        hip,
        lean,
        nod: -0.12,
        look: 1.0,
        near_foot: vec2(-37.5 - 1.5 * pull, 2.5),
        far_foot: vec2(-37.5 + 1.5 * pull, 4.0),
        near_arm: arm_to(hip, lean, vec2(26.0 + 8.0 * pull, 2.0)),
        far_arm: arm_to(hip, lean, vec2(26.0 - 8.0 * pull, 2.5)),
        ..Pose::default()
    }
}

/// How much a low ceiling matters for what he is doing now.
fn share_of_crawling(run: &Run) -> f32 {
    let time = run.action_time;
    match run.action {
        Action::Stand { .. } | Action::Move { .. } | Action::Land { .. } => 1.0,
        Action::PullUp { seconds, .. } => smooth(2.0 * time / seconds - 1.0),
        Action::LowerDown { seconds, .. } => smooth(1.0 - 2.0 * time / seconds),
        _ => 0.0,
    }
}

/// In mid-air he points the hook at its target. His arm kicks back when it fires.
fn shooting(run: &Run, hook: Pos2, progress: f32) -> Pose {
    let target = vec2(
        (hook.x - run.position.x) * run.facing,
        run.position.y - hook.y,
    );
    let kick = smooth((progress - 0.35) / 0.08) * (1.0 - smooth((progress - 0.45) / 0.25));
    let mut pose = flying(run.velocity.y - 150.0, progress, None);
    pose.near_arm = arm_to(pose.hip, pose.lean, target);
    pose.near_arm.elbow += 0.7 * kick;
    pose
}

/// Hanging on the rope with both hands. He pulls his legs up on the way down and
/// throws them forwards on the way up, which is what drives a real swing.
fn swinging(run: &Run) -> Pose {
    let forward = run.rope_angle * run.velocity.x.signum();
    let kick = smooth(forward / 0.7 + 0.5);
    let hip = vec2(mix(-5.0, 3.0, kick), 25.0);
    let lean = mix(0.15, -0.2, kick);
    Pose {
        hip,
        lean,
        nod: mix(0.1, -0.1, kick),
        look: 1.0,
        // His body stays in line with the rope.
        spin: -run.rope_angle * run.facing,
        pivot: GRIP_HEIGHT,
        near_foot: vec2(mix(-10.0, 22.0, kick), mix(8.0, 10.0, kick)),
        far_foot: vec2(mix(-14.0, 17.0, kick), mix(12.0, 5.0, kick)),
        near_arm: arm_to(hip, lean, vec2(0.0, GRIP_HEIGHT + 3.0)),
        far_arm: arm_to(hip, lean, vec2(0.0, GRIP_HEIGHT - 3.0)),
    }
}

/// The start of a leap from wall to wall. First only his head turns to find the
/// target. Then one hand lets go, his body opens up, and he coils to push off.
fn ready_to_leave(progress: f32, run: &Run) -> Pose {
    let hold = climbing(run.stride, run.wall_below);
    let looking = Pose {
        look: -1.0,
        nod: 0.05,
        ..hold
    };
    let coiled = Pose {
        hip: vec2(-7.0, 21.0),
        lean: -0.25,
        near_foot: vec2(WALL_GAP - 2.0, 14.0),
        far_foot: vec2(WALL_GAP - 2.0, 6.0),
        near_arm: Arm {
            shoulder: -1.5,
            elbow: 0.2,
        },
        far_arm: arm_to(vec2(-7.0, 21.0), -0.25, vec2(WALL_GAP - 2.0, 56.0)),
        ..looking
    };
    let looked = Pose::between(hold, looking, smooth(progress / 0.33));
    Pose::between(looked, coiled, smooth((progress - 0.45) / 0.5))
}

fn over_an_edge(run: &Run, hang: Pos2, progress: f32) -> Pose {
    // The edge he holds on to, seen from where his feet are now.
    let edge = vec2(
        (hang.x - run.position.x) * run.facing + WALL_GAP,
        run.position.y - run.edge_y,
    );
    pulling_up(progress, edge)
}

/// How far he gets with pulling himself up. When he is tired he slips back halfway,
/// hangs there for a moment, and tries again.
pub fn struggle(progress: f32, energy: f32) -> f32 {
    let progress = progress.clamp(0.0, 1.0);
    let weak = smooth((0.4 - energy) / 0.25);
    progress + 0.24 * weak * (progress * TAU).sin()
}

/// Hands on the edge, heave, one foot up, and stand.
fn pulling_up(progress: f32, edge: Vec2) -> Pose {
    let heave = smooth(progress / 0.5);
    let hip = vec2(-2.0, 25.0) + vec2(0.0, -6.0) * heave;
    let lean = 0.1 + 0.6 * heave;

    let first_step = smooth((progress - 0.25) / 0.3);
    let on_top = edge + vec2(7.0, 0.0);
    let on_wall = vec2(WALL_GAP - 2.0, 3.0);
    let hanging = Pose {
        hip,
        lean,
        nod: -0.3 * (1.0 - heave),
        look: 1.0,
        near_foot: on_wall + (on_top - on_wall) * first_step,
        far_foot: vec2(edge.x - 3.0, -4.0),
        near_arm: arm_to(hip, lean, edge + vec2(3.0, 0.0)),
        far_arm: arm_to(hip, lean, edge + vec2(1.0, 0.0)),
        ..Pose::default()
    };
    Pose::between(hanging, standing(), smooth((progress - 0.6) / 0.4))
}

/// Curled up into a ball: chin down, knees to his chest.
fn tucked() -> Pose {
    Pose {
        hip: vec2(-8.0, 13.0),
        lean: 0.85,
        nod: 2.1,
        look: 1.0,
        near_foot: vec2(8.0, 7.0),
        far_foot: vec2(4.0, 6.0),
        near_arm: Arm {
            shoulder: 0.1,
            elbow: 0.6,
        },
        far_arm: Arm {
            shoulder: 0.3,
            elbow: 0.6,
        },
        ..Pose::default()
    }
}

fn rolling(progress: f32) -> Pose {
    Pose {
        pivot: MIDDLE,
        spin: TAU * progress.min(1.0),
        ..tucked()
    }
    .on_the_ground()
}

/// Over his hands and back onto his feet, long and stretched. `spread` opens his arms
/// and legs like the spokes of a wheel, and `spring` throws him off the ground.
fn wheeling(progress: f32, spread: f32, spring: f32) -> Pose {
    let stretch = smooth((progress * PI).sin() * 1.8);
    let up_in_the_air = spring * (progress * PI).sin();
    let long = Pose {
        hip: vec2(0.0, 30.0 + up_in_the_air),
        lean: 0.0,
        nod: -0.25,
        look: 1.0,
        near_foot: vec2(40.0 * spread, 3.0 + 10.0 * spread + up_in_the_air),
        far_foot: vec2(-40.0 * spread, 3.0 + 10.0 * spread + up_in_the_air),
        near_arm: Arm {
            shoulder: PI - spread,
            elbow: 0.0,
        },
        far_arm: Arm {
            shoulder: PI + spread,
            elbow: 0.0,
        },
        ..Pose::default()
    };
    Pose {
        pivot: 37.0 + up_in_the_air,
        spin: TAU * smooth(progress) * 0.5 + PI * progress.min(1.0),
        ..Pose::between(striding(0.0, 200.0), long, stretch)
    }
    .on_the_ground()
    .raised(up_in_the_air)
}

/// Straight and narrow, arms crossed in front of the chest.
fn pencil() -> Pose {
    Pose {
        hip: vec2(0.0, 30.0),
        look: 1.0,
        near_foot: vec2(1.5, 0.5),
        far_foot: vec2(-1.5, 3.0),
        near_arm: Arm {
            shoulder: 0.5,
            elbow: 2.0,
        },
        far_arm: Arm {
            shoulder: 0.3,
            elbow: 2.2,
        },
        ..Pose::default()
    }
}

/// Feet first under something low, one hand trailing on the ground.
fn sliding() -> Pose {
    let hip = vec2(-7.0, 6.0);
    let lean = -0.95;
    Pose {
        hip,
        lean,
        nod: 0.75,
        look: 1.0,
        near_foot: vec2(21.0, 3.0),
        far_foot: vec2(9.0, 1.0),
        near_arm: Arm {
            shoulder: 0.9,
            elbow: 0.4,
        },
        far_arm: arm_to(hip, lean, vec2(-32.0, 1.0)),
        ..Pose::default()
    }
}

/// The harder he lands, the deeper he sinks before he straightens up.
fn landing(depth: f32, progress: f32) -> Pose {
    let squash = Pose {
        hip: vec2(-3.0, 15.0),
        lean: 0.6,
        nod: 0.1,
        look: 1.0,
        near_foot: vec2(6.0, 0.0),
        far_foot: vec2(-5.0, 0.0),
        near_arm: Arm {
            shoulder: 0.9,
            elbow: 0.3,
        },
        far_arm: Arm {
            shoulder: 0.5,
            elbow: 0.4,
        },
        ..Pose::default()
    };
    // Down fast, up slowly.
    let sink = if progress < 0.25 {
        smooth(progress / 0.25)
    } else {
        1.0 - smooth((progress - 0.25) / 0.75)
    };
    Pose::between(standing(), squash, sink * depth)
}

/// Landing on the spot: arms forward, and small circles to keep his balance.
fn sticking(depth: f32, time: f32, seconds: f32) -> Pose {
    let balance = 0.35 * (time * 16.0).sin() * (1.0 - time / seconds);
    let mut pose = landing(depth.max(0.6), time / seconds);
    pose.near_arm.shoulder += 0.5 * depth + balance;
    pose.far_arm.shoulder += 0.7 * depth - balance;
    pose
}

fn acting(gesture: Gesture, time: f32, seconds: f32) -> Pose {
    // Rises at the start and falls at the end, for gestures that come and go.
    let presence = smooth(time / 0.45) * smooth((seconds - time) / 0.4);
    let stand = standing();

    match gesture {
        Gesture::LookAround => recorded::WAIT.at_time(time),
        Gesture::PeekDown => {
            let peek = Pose {
                hip: vec2(-5.0, 26.0),
                lean: 0.75 + 0.06 * (time * 2.3).sin(),
                nod: 0.55,
                near_arm: Arm {
                    shoulder: -0.7,
                    elbow: 0.1,
                },
                far_arm: Arm {
                    shoulder: -0.4,
                    elbow: 0.1,
                },
                ..stand
            };
            Pose::between(stand, peek, presence)
        }
        Gesture::Stretch => recorded::YAWN.at_time(time),
        Gesture::CheckWatch => recorded::WATCH.at_time(time),
        Gesture::Cheer => recorded::HAPPY.at_time(time),
        Gesture::Laugh => recorded::LAUGH.at_time(time),
        Gesture::CatchBreath => {
            let bent = Pose {
                hip: vec2(-6.0, 25.5),
                lean: 0.95,
                nod: 0.15,
                near_foot: vec2(4.0, 0.0),
                far_foot: vec2(-2.0, 0.0),
                near_arm: Arm {
                    shoulder: -0.2,
                    elbow: 0.1,
                },
                far_arm: Arm {
                    shoulder: -0.05,
                    elbow: 0.1,
                },
                ..stand
            };
            Pose::between(stand, bent, presence)
        }
        Gesture::Sit => Pose {
            hip: vec2(-6.0, 4.0),
            lean: -0.3,
            nod: 0.08 * (time * 0.8).sin(),
            look: (1.4 * (time * 0.5).sin() + 0.8).clamp(-0.6, 1.0),
            near_foot: vec2(16.0, 0.0),
            far_foot: vec2(11.0, 0.0),
            near_arm: Arm {
                shoulder: -0.75,
                elbow: 0.1,
            },
            far_arm: Arm {
                shoulder: 0.9,
                elbow: 0.3,
            },
            ..Pose::default()
        },
        Gesture::SitOnEdge => {
            // First he lets his legs swing. Later he rests his chin on his hand.
            let later = smooth((time - 0.55 * seconds) / 0.6);
            let dangling = recorded::DANGLE.at_time(time);
            Pose::between(dangling, recorded::CHIN.at_time(time), later)
        }
        Gesture::Wave => recorded::WAVE.at_time(time),
        Gesture::Nap => {
            // His head sinks slowly, then jerks up a little, and sinks again.
            let drowsy = (time / 4.3).fract().powf(0.6);
            let hip = vec2(-6.0, 4.0);
            let lean = 0.45;
            Pose {
                hip,
                lean,
                nod: 0.3 + 0.45 * drowsy * smooth(time / 2.0),
                look: 1.0,
                near_foot: vec2(8.0, 0.0),
                far_foot: vec2(5.0, 0.0),
                // Both hands rest on his knees.
                near_arm: arm_to(hip, lean, vec2(9.0, 13.0)),
                far_arm: arm_to(hip, lean, vec2(7.0, 12.0)),
                ..Pose::default()
            }
        }
    }
}

/// The arm angles that put his hand on a point. If it is too far away, the arm
/// points straight at it.
fn arm_to(hip: Vec2, lean: f32, hand: Vec2) -> Arm {
    let shoulder = hip + upwards(lean) * TORSO;
    arm_from_shoulder(hand - shoulder)
}

/// The same, for a hand that is measured from the shoulder.
pub fn arm_from_shoulder(arm: Vec2) -> Arm {
    let direction = arm.x.atan2(-arm.y);
    let bend = (arm.length() / (2.0 * HALF_ARM)).clamp(0.3, 1.0).acos();
    Arm {
        shoulder: direction - bend,
        elbow: 2.0 * bend,
    }
}

/// Finds the knee between a hip and a foot. If the foot is too far away, the leg
/// is stretched straight and the foot comes along.
fn bend_leg(hip: Vec2, foot: Vec2) -> (Vec2, Vec2) {
    let leg = foot - hip;
    let distance = leg.length().clamp(1.0, 2.0 * HALF_LEG - 0.2);
    let direction = leg.normalized();
    let half = distance / 2.0;
    // Pythagoras: the thigh is the long side, half the distance is the bottom side.
    let knee_out = (HALF_LEG * HALF_LEG - half * half).sqrt();
    let forwards = vec2(-direction.y, direction.x);
    (
        hip + direction * half + forwards * knee_out,
        hip + direction * distance,
    )
}

/// A direction pointing up, tipped forwards by an angle.
fn upwards(lean: f32) -> Vec2 {
    vec2(lean.sin(), lean.cos())
}

fn rotate_forwards(point: Vec2, angle: f32) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    vec2(point.x * cos + point.y * sin, point.y * cos - point.x * sin)
}

fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

/// Goes from 0.0 to 1.0 with a gentle start and end.
pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
