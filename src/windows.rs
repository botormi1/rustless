//! Asks the system where the open windows and the Dock are. Only their places and sizes:
//! never what is in them, what they are called, or a picture of the screen. For the width of
//! the Dock he counts its icons.

use eframe::egui::Rect;

/// Anything smaller than this, in points, is a helper window that nobody notices.
const SMALLEST_WINDOW: f32 = 80.0;

/// macOS keeps the desktop icons on this layer, far below the windows.
#[cfg(target_os = "macos")]
const ICON_LAYER: f64 = -2147483603.0;
#[cfg(target_os = "macos")]
const DOCK_LAYER: f64 = 20.0;

#[derive(Default)]
pub struct Windows {
    /// Where the windows are, from the one in front to the one at the back.
    pub places: Vec<Rect>,
    /// What macOS calls them, and the layer with the desktop icons. `eyes.rs` needs these
    /// numbers. The wallpaper is left out, because a photo is nothing to climb on.
    pub numbers: Vec<u32>,
    /// The Dock, unless it is hidden or at the side, and the number of its window.
    pub dock: Option<Rect>,
    pub dock_number: Option<u32>,
    /// How high the bar at the top of the screen is, or 0.0 when it is hidden.
    pub top_bar: f32,
}

#[cfg(target_os = "macos")]
pub fn find_windows() -> Windows {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::number::CFNumber;
    use core_foundation::string::CFString;
    use core_graphics::geometry::CGRect;
    use core_graphics::window as system;
    use eframe::egui::{pos2, vec2};

    let mut windows = Windows::default();
    measure_screen(&mut windows);
    let on_screen = system::kCGWindowListOptionOnScreenOnly;
    let Some(list) = system::copy_window_info(on_screen, system::kCGNullWindowID) else {
        return windows;
    };

    for item in list.iter() {
        // SAFETY: macOS promises that every item in this list is such a dictionary.
        let window: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(*item as CFDictionaryRef) };
        let number = |name: &'static str| {
            let value = window.find(CFString::from_static_string(name))?;
            value.downcast::<CFNumber>()?.to_f64()
        };
        // Normal windows are on layer 0. Menus, the Dock and Run himself are above it.
        let layer = number("kCGWindowLayer");
        let name = number("kCGWindowNumber").unwrap_or(0.0) as u32;
        if layer == Some(ICON_LAYER) {
            windows.numbers.push(name);
        }
        if layer == Some(DOCK_LAYER) {
            windows.dock_number = Some(name);
        }
        let normal = layer == Some(0.0);
        let can_be_seen = number("kCGWindowAlpha").is_some_and(|alpha| alpha > 0.1);
        let bounds = window
            .find(CFString::from_static_string("kCGWindowBounds"))
            .and_then(|value| value.downcast::<CFDictionary>())
            .and_then(|bounds| CGRect::from_dict_representation(&bounds));
        if let Some(bounds) = bounds
            && normal
            && can_be_seen
        {
            let corner = pos2(bounds.origin.x as f32, bounds.origin.y as f32);
            let size = vec2(bounds.size.width as f32, bounds.size.height as f32);
            if size.min_elem() > SMALLEST_WINDOW {
                windows.places.push(Rect::from_min_size(corner, size));
                windows.numbers.push(name);
            }
        }
    }
    windows
}

/// Windows and Linux come later. Until then he only finds the ground there.
#[cfg(not(target_os = "macos"))]
pub fn find_windows() -> Windows {
    Windows::default()
}

/// Finds the bar at the top and the Dock at the bottom.
#[cfg(target_os = "macos")]
fn measure_screen(windows: &mut Windows) {
    use eframe::egui::{pos2, vec2};
    let marker = objc2::MainThreadMarker::new();
    let Some(screen) = marker.and_then(objc2_app_kit::NSScreen::mainScreen) else {
        return;
    };
    // What macOS leaves free for windows. Here it measures from the bottom of the screen.
    let (all, free) = (screen.frame(), screen.visibleFrame());
    let (width, height) = (all.size.width as f32, all.size.height as f32);
    let below = (free.origin.y - all.origin.y) as f32;
    windows.top_bar = height - below - free.size.height as f32;
    if below > 20.0 {
        // The Dock is always in the middle, but macOS doesn't tell how wide it is. Every
        // icon needs a little more than its own size, and the two ends need the rest.
        let icon = below - 18.0;
        let dock_width = (count_dock_icons() as f32 * icon + 26.0).min(width);
        let corner = pos2((width - dock_width) / 2.0, height - below);
        windows.dock = Some(Rect::from_min_size(corner, vec2(dock_width, below)));
    }
}

/// Counts the apps that you keep in the Dock and the other ones that are open now. The
/// names are only compared, so that no app counts twice.
#[cfg(target_os = "macos")]
fn count_dock_icons() -> usize {
    use objc2::AnyThread;
    use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};
    use objc2_foundation::{NSArray, NSDictionary, NSString, NSUserDefaults, ns_string};

    let mut apps = std::collections::HashSet::from(["com.apple.finder".to_string()]);
    for app in NSWorkspace::sharedWorkspace().runningApplications() {
        if app.activationPolicy() == NSApplicationActivationPolicy::Regular
            && let Some(name) = app.bundleIdentifier()
        {
            apps.insert(name.to_string());
        }
    }
    let settings = NSUserDefaults::alloc();
    let name = ns_string!("com.apple.dock");
    let Some(settings) = NSUserDefaults::initWithSuiteName(settings, Some(name)) else {
        return apps.len() + 1;
    };
    for item in settings
        .arrayForKey(ns_string!("persistent-apps"))
        .iter()
        .flatten()
    {
        let part = |from: &NSDictionary, name: &NSString| from.objectForKey(name);
        let tile = item
            .downcast_ref::<NSDictionary>()
            .and_then(|item| part(item, ns_string!("tile-data")));
        let tile = tile.and_then(|tile| tile.downcast::<NSDictionary>().ok());
        let name = tile.and_then(|tile| part(&tile, ns_string!("bundle-identifier")));
        if let Some(name) = name.and_then(|name| name.downcast::<NSString>().ok()) {
            apps.insert(name.to_string());
        }
    }
    let folders = settings.arrayForKey(ns_string!("persistent-others"));
    let folders = folders.map_or(0, |folders| NSArray::count(&folders));
    // One more for the bin.
    apps.len() + folders + 1
}

/// Lets Run's layer follow you to other desktops and to apps that fill the screen. It also
/// puts him in front of the Dock and the top bar, so that nothing can ever hide him.
#[cfg(target_os = "macos")]
pub fn go_everywhere() {
    use objc2_app_kit::NSWindowCollectionBehavior as Behavior;
    use objc2_app_kit::{NSApplication, NSStatusWindowLevel};
    let Some(marker) = objc2::MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(marker).windows().iter() {
        window.setCollectionBehavior(
            Behavior::CanJoinAllSpaces | Behavior::FullScreenAuxiliary | Behavior::Stationary,
        );
        window.setLevel(NSStatusWindowLevel);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn go_everywhere() {}
