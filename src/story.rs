//! Trouble, and what he makes of it.
//!
//! The body tells the mind what has happened. The mind answers with a feeling, sometimes
//! with a reaction, and it remembers what went wrong, so that he tries again differently.

use crate::feelings::{Kind, Reason, VAIN};
use crate::mind::{Gesture, Mind};
use crate::parkour::Landing;
use crate::route::{Care, Hold, SPRINT, Step, Trick, WALK, length_of};
use crate::world::{HAND_HEIGHT, World, random_between};
use eframe::egui::{Pos2, pos2};

/// Something that has happened to his body.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// He landed on his nose.
    Fell { why: Why, landing: Landing },
    /// One hand came off, but the other one held.
    CaughtHimself,
    /// He stands on top of an edge that he was hanging from.
    GotUp,
    /// A trick worked.
    DidTrick,
    /// He came down from a jump. 0.0 was easy, and 1.0 was all he had.
    Landed { effort: f32 },
    /// He has been climbing for a long time without a break.
    LongHaul,
    /// The window under him has moved.
    GroundMoved,
}

/// Every mistake has a cause that can be seen before it happens.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why {
    ShowingOff,
    Hurrying,
    Tired,
}

/// What he does about an event.
pub enum Reaction {
    CarryOn,
    /// Do this next, and then go on with the plan.
    First(Vec<Step>),
    /// Forget the plan and do this. Afterwards he thinks again.
    Instead(Vec<Step>),
}

/// What goes wrong, or looks wrong, just before a move.
#[derive(Clone, Copy, PartialEq)]
pub enum Omen {
    /// Nothing. He just does it.
    Clean,
    /// He looks at you while he does it, and it works.
    LooksAtYou,
    /// It will end on his nose.
    WillFall(Why),
    /// He will stop at the very last moment.
    LosesHisNerve,
}

/// The edge that gives him trouble, and how often it has.
#[derive(Clone, Copy)]
pub struct Trouble {
    pub edge: Pos2,
    pub tries: u32,
}

/// He doesn't need to fall all the time to be funny.
const TIME_BETWEEN_MISTAKES: f32 = 25.0;
/// Two places on the same edge that are closer together than this are the same to him.
const SAME_PLACE: f32 = 450.0;
/// After this many pull-ups he may show off on one again.
const PULL_UPS_BETWEEN_SHOWS: u32 = 2;

impl Mind {
    /// Called by the body when something has happened.
    pub fn notice(&mut self, event: Event, world: &World, here: usize, at: Pos2) -> Reaction {
        match event {
            Event::Fell { why, landing } => {
                let trick = self.trick_to_repeat.take();
                Reaction::Instead(self.react_to_fall(why, landing, trick, world, here, at))
            }
            Event::CaughtHimself => {
                self.remember_mistake(edge_above(at));
                self.feelings.change_ego(-0.2);
                self.feelings.add(Kind::Startled, 0.7);
                self.tell("One hand slips off, but the other one holds. Nothing happened.");
                Reaction::First(vec![Step::Hang(Hold::LookDown, 0.9, Reason::NearlyFell)])
            }
            Event::GotUp => {
                let Some(trouble) = self.trouble.take_if(|t| is_near(t.edge, at)) else {
                    return Reaction::CarryOn;
                };
                self.feelings.change_ego(0.2);
                self.feelings.add(Kind::Pride, 0.6);
                self.tell(&format!("Up at last, at try {}! Proud.", trouble.tries + 1));
                Reaction::First(vec![
                    Step::Act(Gesture::Cheer, 1.4, Reason::AtLast),
                    // As if he waits for applause.
                    Step::Act(Gesture::LookAtYou, 1.0, Reason::AtLast),
                ])
            }
            Event::DidTrick => {
                self.feelings.change_ego(0.07);
                // Did it work after a fall? Then he wants you to know.
                if self.trick_to_repeat.take().is_none() {
                    return Reaction::CarryOn;
                }
                self.feelings.add(Kind::Pride, 0.6);
                self.tell("The same trick again, and this time it works. Proud.");
                Reaction::First(vec![
                    Step::Act(Gesture::Cheer, 1.4, Reason::AtLast),
                    Step::Act(Gesture::LookAtYou, 1.0, Reason::AtLast),
                ])
            }
            Event::Landed { effort } => {
                if effort > 0.8 {
                    self.feelings.change_ego(0.06);
                    self.feelings.add(Kind::Pride, 0.3);
                    self.tell("That jump took all he had. He is pleased with himself.");
                }
                Reaction::CarryOn
            }
            Event::LongHaul => {
                self.feelings.add(Kind::Worried, 0.4);
                self.tell("This climb goes on and on. He looks how far he has come.");
                Reaction::First(vec![Step::Hang(Hold::LookDown, 1.3, Reason::LongHaul)])
            }
            Event::GroundMoved => {
                self.feelings.add(Kind::Startled, 0.7);
                self.tell("The ground moved! He holds on.");
                Reaction::Instead(vec![
                    Step::Act(Gesture::Brace, 1.0, Reason::GroundMoved),
                    Step::Act(Gesture::LookAtYou, 0.8, Reason::GroundMoved),
                ])
            }
        }
    }

    fn react_to_fall(
        &mut self,
        why: Why,
        landing: Landing,
        trick: Option<(Trick, f32)>,
        world: &World,
        here: usize,
        at: Pos2,
    ) -> Vec<Step> {
        let get_up = Step::Act(Gesture::GetUp, 0.6, Reason::Fell);
        let look = Step::Act(Gesture::LookAtYou, 0.9, Reason::Fell);
        match why {
            Why::ShowingOff => {
                self.feelings.change_ego(-0.35);
                self.feelings.add(Kind::Startled, 0.9);
                self.feelings.add(Kind::Embarrassed, 0.8);
                self.tell("Fell, because he was showing off. Embarrassed. Did you see that?");
                let mut steps = match landing {
                    // From there he gets up by himself.
                    Landing::Bottom => vec![Step::Act(Gesture::ActCasual, 2.6, Reason::Fell)],
                    _ => vec![Step::Act(Gesture::LieThere, 2.4, Reason::Fell), get_up],
                };
                steps.push(look);
                if let Some((trick, direction)) = trick {
                    steps.extend(self.repeat_trick(trick, direction, world, here, at));
                }
                steps
            }
            Why::Hurrying => {
                let again = self.trouble.is_some_and(|t| t.tries > 1);
                let strength = if again { 0.9 } else { 0.6 };
                self.feelings.add(Kind::Cross, strength);
                self.tell("Fell, because he was in a hurry. Cross. Up again at once.");
                vec![get_up, look]
            }
            Why::Tired => {
                self.feelings.add(Kind::LetDown, 0.5);
                self.tell("Fell, because he is tired. He stays down there for a while.");
                let long = random_between(3.0, 5.0);
                vec![Step::Act(Gesture::Sit, long, Reason::Tired), get_up]
            }
        }
    }

    /// He walks back and does the same trick again, unless the fall has cost him too much
    /// confidence, or there is no room for it.
    fn repeat_trick(
        &mut self,
        trick: Trick,
        direction: f32,
        world: &World,
        here: usize,
        at: Pos2,
    ) -> Vec<Step> {
        let ground = &world.perches[here];
        let end = at.x - direction * 40.0;
        let start = end - direction * length_of(trick);
        let run_up = start - direction * 70.0;
        let has_room = run_up > ground.first.x && run_up < ground.last.x;
        if self.feelings.ego < 0.35 || !has_room {
            return vec![];
        }
        self.trick_to_repeat = Some((trick, direction));
        vec![
            Step::MoveTo {
                x: run_up,
                speed: 1.4 * WALK,
            },
            Step::Face(direction),
            Step::Act(Gesture::GetReady, 0.8, Reason::Fell),
            Step::MoveTo {
                x: start,
                speed: 0.8 * SPRINT,
            },
            Step::trick(trick, here, pos2(end, at.y)),
        ]
    }

    fn remember_mistake(&mut self, edge: Pos2) {
        self.last_mistake = self.clock;
        let before = self.trouble.filter(|t| is_near(t.edge, edge));
        self.trouble = Some(Trouble {
            edge,
            tries: before.map_or(1, |t| t.tries + 1),
        });
    }

    /// Does this go wrong? The less strength he has to spare, the likelier it is.
    fn fails(&self, margin: f32, shows_off: bool) -> bool {
        if self.clock - self.last_mistake < TIME_BETWEEN_MISTAKES {
            return false;
        }
        let too_hard = 0.3 * (1.0 - margin).powi(2);
        let careless = if shows_off { 0.45 } else { 0.0 };
        let tired = if self.energy < 0.3 { 0.15 } else { 0.0 };
        fastrand::f32() < 0.01 + too_hard + careless + tired
    }

    fn why(&self, shows_off: bool) -> Why {
        if shows_off {
            Why::ShowingOff
        } else if self.energy < 0.35 {
            Why::Tired
        } else {
            Why::Hurrying
        }
    }

    /// Called while he runs up to a trick.
    pub fn before_trick(&mut self) -> Omen {
        // Trying again is serious, so he looks where he is going.
        if self.trick_to_repeat.is_some() {
            return Omen::Clean;
        }
        let shows_off = self.feelings.playful() > VAIN;
        if self.fails(0.85, shows_off) {
            self.last_mistake = self.clock;
            Omen::WillFall(self.why(shows_off))
        } else if shows_off {
            Omen::LooksAtYou
        } else {
            Omen::Clean
        }
    }

    /// Called while he runs up to a jump. `margin` is how much strength he has to spare.
    pub fn before_jump(&mut self, margin: f32) -> Omen {
        if !self.fails(margin, false) {
            return Omen::Clean;
        }
        self.last_mistake = self.clock;
        if self.energy < 0.35 {
            return Omen::WillFall(Why::Tired);
        }
        self.feelings.change_ego(-0.1);
        self.tell("Too far? He loses his nerve and takes another run at it.");
        Omen::LosesHisNerve
    }

    /// Called while he hangs from an edge and wants to get up. The first time he may do it
    /// the vain way. After a fall he uses both hands, and after two he is absurdly careful.
    pub fn before_pull_up(&mut self, to: usize, at: Pos2, can_fall: bool) -> Vec<Step> {
        let pull_up = |care| Step::PullUp { to, care };
        let tries = self
            .trouble
            .filter(|t| is_near(t.edge, edge_above(at)))
            .map_or(0, |t| t.tries);
        self.pull_ups_since_show += 1;
        match tries {
            0 => {}
            1 if fastrand::f32() < 0.35 => {
                self.tell("Both hands this time. Nearly...");
                return vec![Step::SlipOff { why: None }, pull_up(Care::Slow)];
            }
            1 => {
                self.tell("Both hands this time.");
                return vec![pull_up(Care::Sure)];
            }
            _ => {
                self.tell("Now he is absurdly careful.");
                let look = Step::Hang(Hold::LookDown, 1.4, Reason::NearlyFell);
                return vec![look, pull_up(Care::Slow)];
            }
        }

        let shows_off =
            self.feelings.playful() > VAIN && self.pull_ups_since_show > PULL_UPS_BETWEEN_SHOWS;
        let fails = self.fails(0.6 + 0.4 * self.energy, shows_off);
        let mut steps = vec![];
        if shows_off {
            self.pull_ups_since_show = 0;
            self.tell("Look, one hand!");
            steps.push(Step::Hang(Hold::OneHand, 1.4, Reason::ShowingOff));
        } else if fails && self.energy < 0.35 {
            steps.push(Step::Hang(Hold::LookDown, 1.0, Reason::Tired));
        }
        if fails {
            self.last_mistake = self.clock;
            let why = self.why(shows_off);
            // Where there is nothing to fall on, only one hand comes off.
            if can_fall {
                self.remember_mistake(edge_above(at));
                steps.push(Step::SlipOff { why: Some(why) });
                return steps;
            }
            steps.push(Step::SlipOff { why: None });
        }
        steps.push(pull_up(Care::Sure));
        steps
    }

    /// One line for his diary, which only exists while somebody reads it (`--diary`).
    /// It is about him, never about what is on the screen.
    pub fn tell(&self, line: &str) {
        if self.keeps_diary {
            println!("{:6.1}  {line}", self.clock);
        }
    }
}

fn is_near(a: Pos2, b: Pos2) -> bool {
    (a.x - b.x).abs() < SAME_PLACE && (a.y - b.y).abs() < 10.0
}

/// The edge that he holds when he hangs with his feet here.
fn edge_above(feet: Pos2) -> Pos2 {
    pos2(feet.x, feet.y - HAND_HEIGHT)
}
