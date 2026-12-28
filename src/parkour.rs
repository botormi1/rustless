//! Run's sense for parkour: which way to take, and how to land.
//!
//! He weighs every way he can think of and takes the one that costs least. Plain
//! moves are cheap, so a special move only appears when the situation asks for it.

use crate::world::{Link, WALL_GAP, Way, launch, random_between};
use eframe::egui::{Pos2, Rect};

/// Run's height, used to judge drops.
const HEIGHT: f32 = 66.0;
/// The fastest he can leave the ground when he is completely fresh.
const BEST_RUNNING_JUMP: f32 = 330.0;
const BEST_STANDING_JUMP: f32 = 230.0;
const TYPICAL_SPEED: f32 = 220.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Landing {
    /// Bend the knees and keep moving.
    Soft,
    /// Roll over the shoulder to turn a hard fall into speed.
    Roll,
    /// Land on the spot, on the balls of his feet, and stay there.
    Stick,
}

/// What he knows when he chooses.
pub struct Situation {
    pub x: f32,
    /// Where he will be heading after this move.
    pub onward_x: f32,
    pub start: Rect,
    pub goal: Rect,
    pub energy: f32,
    /// 0.0 is pure parkour, 1.0 is free running.
    pub style: f32,
}

#[derive(Clone, Copy)]
pub struct Choice {
    pub link: Link,
    pub landing: Landing,
    /// Jump from a standstill with both feet, instead of from a run.
    pub standing: bool,
    /// How much strength he has to spare: 0.0 is his limit, 1.0 is effortless.
    pub margin: f32,
    /// Roughly how many seconds the move costs, with effort and risk added.
    cost: f32,
}

/// Weighs the ways he can think of, and picks the cheapest one.
pub fn choose(ways: &[Link], situation: &Situation) -> Option<Choice> {
    let choices = ways.iter().map(|link| weigh(*link, situation));
    choices.min_by(|a, b| a.cost.total_cmp(&b.cost))
}

fn weigh(link: Link, situation: &Situation) -> Choice {
    let tired = 1.0 - situation.energy;
    let start_y = situation.start.top();
    let mut choice = Choice {
        link,
        landing: Landing::Soft,
        standing: false,
        margin: 1.0,
        cost: 0.0,
    };

    // Each way costs time and effort, and ends somewhere.
    let (seconds, effort, end) = match link.way {
        Way::Jump { land } => {
            let takeoff = Pos2::new(link.from_x, start_y);
            let (velocity, flight_time) = launch(takeoff, land);
            choice.landing = choose_landing(takeoff, land, velocity.x, situation);
            // A small target asks for a careful jump from a standstill.
            let small_target = situation.goal.width() < blur(200.0);
            let easy_enough = velocity.x.abs() < 0.8 * BEST_STANDING_JUMP;
            choice.standing = small_target && easy_enough && choice.landing == Landing::Stick;
            choice.margin = margin(velocity.x, choice.standing, tired);

            let hesitation = if choice.standing { 0.4 } else { 0.0 };
            let mut impact = drop_effort(land.y - start_y, choice.landing) * (1.0 + tired);
            if choice.landing == Landing::Stick && !choice.standing {
                // Stopping dead from full speed takes strength too.
                impact += 0.8 * velocity.x.abs() / BEST_RUNNING_JUMP;
            }
            (flight_time + hesitation, impact, land)
        }
        Way::ClimbBox { grab, top, .. } => {
            let seconds = 1.8 + (grab.y - top.y) / 90.0;
            (seconds, 0.5 + 1.2 * tired, top)
        }
        Way::ClimbScreen {
            grab, leave, land, ..
        } => {
            let seconds = 1.8 + (grab.y - leave.y) / 90.0;
            choice.landing = choose_landing(leave, land, launch(leave, land).0.x, situation);
            (seconds, 0.5 + 1.5 * tired, land)
        }
        Way::LowerDown { hang, land, .. } => {
            let effort = drop_effort(land.y - hang.y, Landing::Soft);
            (1.6, effort * (1.0 + tired), land)
        }
    };

    let running = (link.from_x - situation.x).abs() + (situation.onward_x - end.x).abs();
    let risk = if choice.margin < 0.0 {
        5.0
    } else {
        0.8 * (1.0 - choice.margin).powi(2)
    };
    // The freer his style, the more a whim can win over the shortest way.
    let whim = random_between(0.0, 0.3 + 1.5 * situation.style);
    choice.cost = seconds + running / TYPICAL_SPEED + effort + risk + whim;
    choice
}

/// How far he is from the longest jump he can make right now.
fn margin(speed_needed: f32, standing: bool, tired: f32) -> f32 {
    let best = if standing {
        BEST_STANDING_JUMP
    } else {
        BEST_RUNNING_JUMP
    };
    1.0 - speed_needed.abs() / (best * (1.0 - 0.3 * tired))
}

/// Falling further than his own height hurts, unless he rolls out of it.
fn drop_effort(drop: f32, landing: Landing) -> f32 {
    let heights = (drop / HEIGHT - 1.0).max(0.0);
    let share_he_feels = if landing == Landing::Roll { 0.15 } else { 0.7 };
    heights * share_he_feels
}

fn choose_landing(takeoff: Pos2, land: Pos2, speed: f32, situation: &Situation) -> Landing {
    let direction = speed.signum();
    let end = if direction > 0.0 {
        situation.goal.right()
    } else {
        situation.goal.left()
    };
    let room_ahead = (end - land.x) * direction;
    let goes_on = (situation.onward_x - land.x) * direction > 40.0;
    let drop = land.y - takeoff.y;

    // Tired legs give in sooner, so he already rolls out of smaller drops.
    let too_hard_for_legs = blur(HEIGHT * (0.9 + 0.4 * situation.energy));
    let can_roll = speed.abs() > 80.0 && room_ahead > 115.0;
    if drop > too_hard_for_legs && can_roll && (goes_on || drop > 2.0 * HEIGHT) {
        Landing::Roll
    } else if room_ahead < 55.0 || !goes_on {
        Landing::Stick
    } else {
        Landing::Soft
    }
}

/// How likely he is to do something just because it is beautiful.
pub fn chance_of_flair(style: f32, energy: f32, margin: f32) -> f32 {
    if energy < 0.5 || margin < 0.3 {
        return 0.0;
    }
    style * (0.35 + 0.15 * style)
}

/// Nobody judges the same drop exactly the same way twice.
fn blur(limit: f32) -> f32 {
    limit * random_between(0.85, 1.15)
}

/// Where he stands after taking a link, before any roll.
pub fn arrival_x(link: Link) -> f32 {
    match link.way {
        Way::Jump { land } | Way::ClimbScreen { land, .. } | Way::LowerDown { land, .. } => land.x,
        Way::ClimbBox { top, facing, .. } => top.x + facing * (WALL_GAP + 12.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::pos2;

    /// Drops off a high box onto a wide floor many times, and counts the choices.
    fn share_of(landing: Landing, drop: f32, energy: f32, room: f32) -> f32 {
        fastrand::seed(3);
        let start = Rect::from_min_max(pos2(0.0, 100.0), pos2(200.0, 130.0));
        let goal = Rect::from_min_max(pos2(0.0, 100.0 + drop), pos2(280.0 + room, 600.0));
        let situation = Situation {
            x: 50.0,
            onward_x: 280.0 + room,
            start,
            goal,
            energy,
            style: 0.3,
        };
        let way = Way::Jump {
            land: pos2(280.0, goal.top()),
        };
        let link = Link {
            from_x: 190.0,
            to: 1,
            way,
        };
        let hits = (0..500)
            .filter(|_| weigh(link, &situation).landing == landing)
            .count();
        hits as f32 / 500.0
    }

    #[test]
    fn landings_suit_the_drop() {
        assert_eq!(share_of(Landing::Soft, 30.0, 1.0, 400.0), 1.0);
        assert_eq!(share_of(Landing::Roll, 150.0, 1.0, 400.0), 1.0);
        assert_eq!(share_of(Landing::Stick, 150.0, 1.0, 40.0), 1.0);
    }

    #[test]
    fn tired_legs_roll_sooner() {
        let fresh = share_of(Landing::Roll, 70.0, 1.0, 400.0);
        let tired = share_of(Landing::Roll, 70.0, 0.1, 400.0);
        assert!(tired > fresh + 0.3, "tired {tired}, fresh {fresh}");
    }

    #[test]
    fn pure_parkour_has_no_flair() {
        assert_eq!(chance_of_flair(0.0, 1.0, 1.0), 0.0);
        assert_eq!(chance_of_flair(1.0, 0.3, 1.0), 0.0);
    }
}
