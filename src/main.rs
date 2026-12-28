//! Rustless: a small, restless character with a life of his own.
//!
//! This file opens the window, keeps time, and lets him out only while nobody uses the
//! computer. The rest is split up like this:
//! `world` is where he lives, `mind` decides, `parkour` picks
//! his moves, `run` is his body, `pose` works out
//! how that body looks, `recorded` holds moves of real people, `scarf` trails behind
//! him, `draw` paints it all, and `topbar` is the icon at the top of the screen.

mod draw;
mod mind;
mod parkour;
mod pose;
mod recorded;
mod rope;
mod run;
mod scarf;
mod topbar;
mod world;

use eframe::egui;
use run::Run;
use std::time::Duration;
use system_idle_time::get_idle_time;
use topbar::TopBar;
use world::World;

/// Run's life moves in equal small steps, however fast the screen is.
const TIME_STEP: f32 = 1.0 / 120.0;
/// How often he checks whether you have left, while he is hiding.
const TIME_BETWEEN_PEEKS: Duration = Duration::from_millis(200);

struct App {
    top_bar: TopBar,
    style: f32,
    world: World,
    run: Run,
    /// Real time that has passed but that Run hasn't lived through yet.
    waiting_time: f32,
}

impl App {
    fn new(size: egui::Vec2, style: f32, top_bar: TopBar) -> Self {
        let world = World::busy_screen(size);
        let run = Run::new(&world, style);
        Self {
            top_bar,
            style,
            world,
            run,
            waiting_time: 0.0,
        }
    }

    /// True while nobody has touched the mouse or the keyboard for long enough. One
    /// touch, and the count starts at zero again, so he is gone at once.
    fn nobody_is_here(&self) -> bool {
        // If the system can't tell, stay hidden rather than get in the way.
        get_idle_time().is_ok_and(|time| time.as_secs_f32() >= self.top_bar.wait)
    }
}

impl eframe::App for App {
    /// Called once for every frame on the screen.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.top_bar.handle_clicks() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // While you are here he is nowhere to be seen, and his life stands still.
        if !self.nobody_is_here() {
            ui.ctx().request_repaint_after(TIME_BETWEEN_PEEKS);
            return;
        }

        // When the window gets its real size, or the screen changes, start afresh.
        let size = ui.ctx().content_rect().size() / draw::SCALE;
        if size != self.world.size && size.x > 400.0 && size.y > 300.0 {
            self.world = World::busy_screen(size);
            self.run = Run::new(&self.world, self.style);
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

/// Reads `--style 0.5` from the command line. That is also what he does without it.
fn style_from_command_line() -> f32 {
    let words: Vec<String> = std::env::args().collect();
    let Some(flag) = words.iter().position(|word| word == "--style") else {
        return 0.5;
    };
    match words
        .get(flag + 1)
        .and_then(|number| number.parse::<f32>().ok())
    {
        Some(style) => style.clamp(0.0, 1.0),
        None => {
            eprintln!("--style needs a number from 0.0 (parkour) to 1.0 (free running)");
            std::process::exit(1);
        }
    }
}

fn main() -> eframe::Result {
    let style = style_from_command_line();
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
    let mut options = eframe::NativeOptions {
        viewport: layer,
        ..Default::default()
    };
    // He lives in the top bar, so he needs no icon in the Dock.
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activation_policy(ActivationPolicy::Accessory);
        }));
    }
    let start = move |_: &eframe::CreationContext| -> Result<Box<dyn eframe::App>, _> {
        Ok(Box::new(App::new(start_size, style, TopBar::new()?)))
    };
    eframe::run_native("Rustless", options, Box::new(start))
}
