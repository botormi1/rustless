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
    fn new(size: egui::Vec2) -> Self {
        let world = World::scattered(size);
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
        // When the window gets its real size, or the screen changes, start afresh.
        let size = ui.ctx().content_rect().size();
        if size != self.world.size && size.x > 400.0 && size.y > 300.0 {
            *self = App::new(size);
        }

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

    /// An invisible background, so that only Run and his platforms can be seen.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }
}

fn main() -> eframe::Result {
    // A see-through layer that fills the desktop and floats above other windows.
    // Clicks pass straight through it to whatever is underneath.
    let start_size = egui::vec2(960.0, 600.0);
    let layer = egui::ViewportBuilder::default()
        .with_inner_size(start_size)
        .with_maximized(true)
        .with_decorations(false)
        .with_has_shadow(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_mouse_passthrough(true)
        .with_active(false);
    let options = eframe::NativeOptions {
        viewport: layer,
        ..Default::default()
    };
    let start = move |_: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        Ok(Box::new(App::new(start_size)))
    };
    eframe::run_native("Rustless", options, Box::new(start))
}
