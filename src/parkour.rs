//! Run's sense for parkour: which way to go, and how to land.
//!
//! Every move has a price in seconds, with effort, risk and boredom added. Long runs
//! and long climbs bore him, so he looks for ways with a lot to do.

use crate::world::{Link, Perch, STANDING_ROOM, Way, World, launch, random_between};
use eframe::egui::Pos2;

/// Run's height, used to judge drops.
const HEIGHT: f32 = 67.0;
const BEST_RUNNING_JUMP: f32 = 340.0;
const BEST_STANDING_JUMP: f32 = 230.0;
const TYPICAL_SPEED: f32 = 220.0;
const CRAWLING_SPEED: f32 = 100.0;
const CLIMBING_SPEED: f32 = 100.0;
const SLIDING_SPEED: f32 = 280.0;
/// Hand over hand along the top bar.
pub const BAR_SPEED: f32 = 125.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Landing {
    /// Bend the knees and keep moving.
    Soft,
    /// Roll over the shoulder to turn a hard fall into speed.
    Roll,
    /// Land on the spot, on the balls of his feet, and stay there.
    Stick,
}

/// A gap that is worth a swing, about nine metres.
const WIDE_GAP: f32 = 340.0;
/// The price of climbing up or sliding down the rope.
pub const ROPE_CLIMB: f32 = 25.0;
/// Shorter flights than this leave no time for a trick.
pub const TIME_FOR_A_TRICK: f32 = 0.38;

/// What matters about him when he chooses.
#[derive(Clone, Copy)]
pub struct Condition {
    pub energy: f32,
    /// 0.0 is pure parkour, 1.0 is free running.
    pub style: f32,
    /// How special the rope is right now. It drops to 0.0 when he uses it, and is back at
    /// 1.0 after a long while.
    pub rope_is_special: f32,
    /// Where his last hook was, because the same swing again would be dull.
    pub last_hook: Pos2,
    /// 1.0 when one trick has followed the other, 0.0 when nothing has happened lately.
    pub flow: f32,
    /// Grows from 0.0 to 1.0 while he does no tricks, until he can't resist.
    pub itch: f32,
    /// How many times in a row he has just pulled himself up.
    pub pull_ups: u32,
}

/// Counts the pull-ups in a row. Leaping to the next wall is part of the same old
/// sentence, but anything else starts the count again.
pub fn count_pull_ups(before: u32, link: &Link, goal: &Perch) -> u32 {
    match link.way {
        Way::PullUp => before + 1,
        Way::Jump if !goal.is_top() => before,
        _ => 0,
    }
}

/// A way to somewhere, and how boring it is: its price for each move in it.
pub struct Route {
    pub links: Vec<Link>,
    pub boredom: f32,
}

/// Finds the cheapest way from one place to another. This is Dijkstra's algorithm:
/// always go on from the cheapest perch that hasn't been looked at yet.
pub fn find_route(
    world: &World,
    (start, start_place): (usize, Pos2),
    (goal, goal_place): (usize, Pos2),
    condition: Condition,
) -> Option<Route> {
    let count = world.perches.len();
    let mut price = vec![f32::INFINITY; count];
    let mut arrived_by: Vec<Option<(usize, Link)>> = vec![None; count];
    let mut pull_ups = vec![condition.pull_ups; count];
    let mut has_swung = vec![false; count];
    let mut done = vec![false; count];
    price[start] = 0.0;

    while let Some(here) = cheapest(&price, &done) {
        done[here] = true;
        let place = arrived_by[here].map_or(start_place, |(_, link)| link.arrive);
        for link in &world.links[here] {
            let mut total = price[here]
                + travel_price(world, here, place, link.leave, condition)
                + move_price(link, condition);
            if link.to == goal {
                total += travel_price(world, goal, link.arrive, goal_place, condition);
            }
            let in_a_row = count_pull_ups(pull_ups[here], link, &world.perches[link.to]);
            if matches!(link.way, Way::PullUp) {
                // The same thing again is dull, and a third time only if he must.
                total += match in_a_row {
                    1 => 0.0,
                    2 => 2.5,
                    _ => 40.0,
                };
            }
            let swings = matches!(link.way, Way::Swing(_));
            if swings && has_swung[here] {
                total += 30.0; // Once is a treat. Twice in a row is a habit.
            }
            if total < price[link.to] {
                has_swung[link.to] = has_swung[here] || swings;
                pull_ups[link.to] = in_a_row;
                price[link.to] = total;
                arrived_by[link.to] = Some((here, *link));
            }
        }
    }

    // Follow the links back from the goal to the start.
    let mut links = vec![];
    let mut here = goal;
    while here != start {
        let (before, link) = arrived_by[here]?;
        links.push(link);
        here = before;
    }
    links.reverse();
    let mut boredom = price[goal] / (links.len() as f32 + 1.0);
    if start == goal {
        boredom = travel_price(world, goal, start_place, goal_place, condition);
    }
    Some(Route { links, boredom })
}

fn cheapest(price: &[f32], done: &[bool]) -> Option<usize> {
    let open = (0..price.len()).filter(|p| !done[*p] && price[*p].is_finite());
    open.min_by(|a, b| price[*a].total_cmp(&price[*b]))
}

/// What it costs to run, crawl or climb along a perch.
fn travel_price(world: &World, perch: usize, from: Pos2, to: Pos2, him: Condition) -> f32 {
    let distance = from.distance(to);
    if world.perches[perch].is_under() {
        return distance / BAR_SPEED + (distance / 500.0).powi(2);
    }
    if !world.perches[perch].is_top() {
        if to.y > from.y {
            return distance / SLIDING_SPEED;
        }
        // A long climb wears him out, so he would rather mix it with other moves. But a
        // big window has nothing else to offer, so there is a limit to his complaints.
        let weariness = (distance / 80.0).powi(2).min(8.0);
        return distance / CLIMBING_SPEED * (1.5 - 0.5 * him.energy) + weariness;
    }
    // Look at a few places on the way to see how much of it he has to crawl.
    let low_places = (0..=6).filter(|step| {
        let place = from + (to - from) * (*step as f32 / 6.0);
        world.headroom(place) < STANDING_ROOM
    });
    let crawled = low_places.count() as f32 / 7.0;
    let boredom = (distance / 400.0).powi(2);
    distance * (crawled / CRAWLING_SPEED + (1.0 - crawled) / TYPICAL_SPEED) + boredom
}

fn move_price(link: &Link, him: Condition) -> f32 {
    let tired = 1.0 - him.energy;
    let price = match link.way {
        Way::Jump => {
            let (velocity, flight_time) = launch(link.leave, link.arrive);
            let risk = 1.0 * (1.0 - margin(velocity.x, false, him.energy)).powi(2);
            // An itch makes a gap with time for a trick worth a detour.
            let calm = if flight_time > TIME_FOR_A_TRICK && link.arrive.y >= link.leave.y {
                1.0 - 0.7 * him.itch
            } else {
                1.0 + 1.5 * him.itch
            };
            calm * (flight_time + 0.1) + risk + drop_price(link) * (1.0 + tired)
        }
        Way::LetGo => 0.6 + drop_price(link) * (1.0 + tired),
        Way::PullUp => 1.4 + 1.5 * tired,
        Way::Reach => 0.6 + tired,
        Way::LowerDown => 1.0,
        // Hands and feet come first. The rope has to earn its moment: a wide gap with
        // only a long way around it, or the high point of a combo. It is never due.
        Way::Swing(swing) => {
            let across = (link.arrive.x - link.leave.x).abs();
            let small_gap = (1.0 - across / WIDE_GAP).max(0.0);
            let climbs = link.arrive.y < link.leave.y;
            let same_again = swing.hook.distance(him.last_hook) < 300.0;
            let dull = climbs || same_again;
            14.0 - 10.0 * him.flow
                + 20.0 * (1.0 - him.rope_is_special)
                + 3.0 * tired
                + 15.0 * small_gap
                + if dull { 20.0 } else { 0.0 }
        }
        // Climbing a rope is slow and hard, so only when nothing else goes up there.
        Way::ClimbRope | Way::SlideDownRope => ROPE_CLIMB,
    };
    // The freer his style, the more a whim can win over the shortest way.
    price + random_between(0.0, 0.3 + 1.2 * him.style)
}

/// Falling further than his own height is hard work, even for him.
fn drop_price(link: &Link) -> f32 {
    ((link.arrive.y - link.leave.y) / HEIGHT - 0.8).max(0.0)
}

/// How much strength he has to spare: 0.0 is his limit, 1.0 is effortless.
pub fn margin(speed_needed: f32, standing: bool, energy: f32) -> f32 {
    let best = if standing {
        BEST_STANDING_JUMP
    } else {
        BEST_RUNNING_JUMP
    };
    1.0 - speed_needed.abs() / (best * (0.75 + 0.25 * energy))
}

/// Decides how to come down on top of a box. `onward_x` is where he goes next.
pub fn choose_landing(link: &Link, goal: &Perch, onward_x: f32, energy: f32) -> Landing {
    let direction = (link.arrive.x - link.leave.x).signum();
    let end = if direction > 0.0 {
        goal.last.x
    } else {
        goal.first.x
    };
    let room_ahead = (end - link.arrive.x) * direction;
    let goes_on = (onward_x - link.arrive.x) * direction > 40.0;
    let sideways = (link.arrive.x - link.leave.x).abs() > 40.0;
    let drop = link.arrive.y - link.leave.y;

    // Tired legs give in sooner, so he already rolls out of smaller drops.
    let too_hard_for_legs = blur(HEIGHT * (0.75 + 0.4 * energy));
    let can_roll = sideways && room_ahead > 115.0;
    if drop > too_hard_for_legs && can_roll {
        Landing::Roll
    } else if !goes_on {
        Landing::Stick
    } else {
        Landing::Soft
    }
}

/// Tired legs don't trust themselves with a run-up to a small target.
pub fn jumps_from_standstill(link: &Link, goal: &Perch, energy: f32) -> bool {
    let speed = launch(link.leave, link.arrive).0.x;
    energy < 0.4 && goal.last.x - goal.first.x < blur(170.0) && margin(speed, true, energy) > 0.15
}

/// How likely he is to turn a plain move into a trick.
pub fn chance_of_trick(him: Condition, margin: f32) -> f32 {
    if him.energy < 0.3 || margin < 0.1 {
        return 0.0;
    }
    let usual = him.style.sqrt() * (0.4 + 0.5 * him.energy);
    usual + (1.0 - usual) * him.itch * him.style.sqrt()
}

/// Nobody judges the same drop exactly the same way twice.
fn blur(limit: f32) -> f32 {
    limit * random_between(0.85, 1.15)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Surface;
    use eframe::egui::pos2;

    /// Drops onto a wide box many times, and counts how he chooses to land.
    fn share_of(landing: Landing, drop: f32, energy: f32, room: f32) -> f32 {
        fastrand::seed(3);
        let goal = Perch {
            surface: Surface::Top,
            first: pos2(0.0, drop),
            last: pos2(300.0 + room, drop),
            on_box: Some(1),
            wall_end: drop,
            is_bar: false,
        };
        let link = Link {
            to: 1,
            leave: pos2(200.0, 0.0),
            arrive: pos2(300.0, drop),
            way: Way::Jump,
        };
        let choose = || choose_landing(&link, &goal, 300.0 + room, energy);
        (0..500).filter(|_| choose() == landing).count() as f32 / 500.0
    }

    #[test]
    fn landings_suit_the_drop() {
        assert_eq!(share_of(Landing::Soft, 30.0, 1.0, 400.0), 1.0);
        assert_eq!(share_of(Landing::Roll, 110.0, 1.0, 400.0), 1.0);
        assert_eq!(share_of(Landing::Stick, 110.0, 1.0, 40.0), 1.0);
    }

    #[test]
    fn tired_legs_roll_sooner() {
        let fresh = share_of(Landing::Roll, 65.0, 1.0, 400.0);
        let tired = share_of(Landing::Roll, 65.0, 0.1, 400.0);
        assert!(tired > fresh + 0.3, "tired {tired}, fresh {fresh}");
    }

    #[test]
    fn pure_parkour_and_tired_legs_do_no_tricks() {
        let him = |energy, style| Condition {
            energy,
            style,
            rope_is_special: 1.0,
            last_hook: Pos2::ZERO,
            flow: 0.0,
            itch: 0.0,
            pull_ups: 0,
        };
        assert_eq!(chance_of_trick(him(1.0, 0.0), 1.0), 0.0);
        assert_eq!(chance_of_trick(him(0.2, 1.0), 1.0), 0.0);
    }
}
