//! Rustless: a small, restless character with a life of his own.
//!
//! This file opens the window and keeps time. The rest is split up like this:
//! `world` is where he lives, `mind` decides, `run` is his body, `pose` works out
//! how that body looks, `scarf` trails behind him, and `draw` paints it all.

mod draw;
mod mind;
mod pose;
mod run;
mod scarf;
mod world;

use eframe::egui;
use run::Run;
use world::World;

/// Run's life moves in equal small steps, however fast the screen is.
const TIME_STEP: f32 = 1.0 / 120.0;

struct App {
    world: World,
    run: Run,
    /// Real time that has passed but that Run hasn't lived through yet.
    waiting_time: f32,
}

impl App {
    fn new() -> Self {
        let world = World::example();
        let run = Run::new(&world);
        Self {
            world,
            run,
            waiting_time: 0.0,
        }
    }
}

impl eframe::App for App {
    /// Called once for every frame on the screen.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // After a long pause, such as a sleeping Mac, don't try to catch up.
        let elapsed = ui.input(|input| input.unstable_dt);
        self.waiting_time += elapsed.min(0.1);
        while self.waiting_time >= TIME_STEP {
            self.run.update(TIME_STEP, &self.world);
            self.waiting_time -= TIME_STEP;
        }

        draw::scene(ui.painter(), &self.world, &self.run);
        ui.ctx().request_repaint();
    }
}

fn main() -> eframe::Result {
    let window = egui::ViewportBuilder::default()
        .with_inner_size(World::example().size)
        .with_resizable(false);
    let options = eframe::NativeOptions {
        viewport: window,
        ..Default::default()
    };
    eframe::run_native("Rustless", options, Box::new(|_| Ok(Box::new(App::new()))))
}
