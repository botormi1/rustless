//! Asks the system where the open windows and the Dock are. Only their places and sizes:
//! never what is in them, what they are called, or a picture of the screen.

use eframe::egui::Rect;

/// Anything smaller than this, in points, is a helper window that nobody notices.
const SMALLEST_WINDOW: f32 = 80.0;

/// macOS keeps the desktop icons on this layer, far below the windows.
#[cfg(target_os = "macos")]
const ICON_LAYER: f64 = -2147483603.0;

pub struct Windows {
    /// Where the windows are, from the one in front to the one at the back.
    pub places: Vec<Rect>,
    /// What macOS calls them, and the layer with the desktop icons. `eyes.rs` needs these
    /// numbers. The wallpaper is left out, because a photo is nothing to climb on.
    pub numbers: Vec<u32>,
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

    let mut windows = Windows {
        places: vec![],
        numbers: vec![],
    };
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
    Windows {
        places: vec![],
        numbers: vec![],
    }
}

/// How high the Dock is, in points: 0.0 when it is hidden or at the side.
#[cfg(target_os = "macos")]
pub fn dock_height() -> f32 {
    let marker = objc2::MainThreadMarker::new();
    let Some(screen) = marker.and_then(objc2_app_kit::NSScreen::mainScreen) else {
        return 0.0;
    };
    // macOS measures from the bottom of the screen here.
    let height = screen.visibleFrame().origin.y - screen.frame().origin.y;
    if height > 20.0 { height as f32 } else { 0.0 }
}

#[cfg(not(target_os = "macos"))]
pub fn dock_height() -> f32 {
    0.0
}

/// Lets Run's layer follow you to other desktops and to apps that fill the screen.
#[cfg(target_os = "macos")]
pub fn go_everywhere() {
    use objc2_app_kit::{NSApplication, NSWindowCollectionBehavior as Behavior};
    let Some(marker) = objc2::MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(marker).windows().iter() {
        window.setCollectionBehavior(
            Behavior::CanJoinAllSpaces | Behavior::FullScreenAuxiliary | Behavior::Stationary,
        );
    }
}

#[cfg(not(target_os = "macos"))]
pub fn go_everywhere() {}
