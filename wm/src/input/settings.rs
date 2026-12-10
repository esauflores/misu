//! Input settings, the config file's `input`: the keyboard's layout and
//! repeat (every seat's), touchpads' and mice's libinput options (on real
//! hardware, as each device connects and again on `reload`), and focus
//! following the mouse.
//!
//! ```json
//! "input": {
//!   "keyboard": {"layout": "us", "variant": "", "options": "", "repeat_rate": 25, "repeat_delay": 600},
//!   "touchpad": {"tap": true, "natural_scroll": true, "drag": true, "click_method": "clickfinger", "dwt": true},
//!   "mouse": {"natural_scroll": false, "accel_speed": 0.0},
//!   "focus_follows_mouse": true
//! }
//! ```
//!
//! A pointer option left out keeps libinput's default.

use serde::{Deserialize, Deserializer, de::Error};
use smithay::{
    input::keyboard::XkbConfig,
    reexports::input::{self as libinput, DeviceCapability},
};

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputConfig {
    pub keyboard: Keyboard,
    pub touchpad: Pointer,
    pub mouse: Pointer,
    /// A window gets the seat's keyboard when its pointer moves onto it.
    pub focus_follows_mouse: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Keyboard {
    pub layout: String,
    pub variant: String,
    pub options: String,
    pub model: String,
    /// Repeats a second.
    pub repeat_rate: i32,
    /// Milliseconds before repeating.
    pub repeat_delay: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pointer {
    pub tap: Option<bool>,
    pub drag: Option<bool>,
    pub natural_scroll: Option<bool>,
    /// Disable while typing.
    pub dwt: Option<bool>,
    #[serde(deserialize_with = "click_method")]
    pub click_method: Option<libinput::ClickMethod>,
    /// -1 to 1.
    pub accel_speed: Option<f64>,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            layout: "us".into(),
            variant: String::new(),
            options: String::new(),
            model: String::new(),
            repeat_rate: 25,
            repeat_delay: 600,
        }
    }
}

fn click_method<'de, D: Deserializer<'de>>(d: D) -> Result<Option<libinput::ClickMethod>, D::Error> {
    match String::deserialize(d)?.as_str() {
        "clickfinger" => Ok(Some(libinput::ClickMethod::Clickfinger)),
        "button_areas" => Ok(Some(libinput::ClickMethod::ButtonAreas)),
        _ => Err(D::Error::custom("click_method must be \"clickfinger\" or \"button_areas\"")),
    }
}

impl InputConfig {
    /// What the types can't say: the ranges.
    pub fn check(self) -> Result<Self, String> {
        let k = &self.keyboard;
        if ![k.repeat_rate, k.repeat_delay].iter().all(|n| (1..=10_000).contains(n)) {
            return Err("keyboard repeat_rate and repeat_delay must be from 1 to 10000".into());
        }
        if [&self.touchpad, &self.mouse].iter().any(|p| p.accel_speed.is_some_and(|s| !(-1.0..=1.0).contains(&s))) {
            return Err("accel_speed must be from -1 to 1".into());
        }
        Ok(self)
    }

    /// Set a libinput device's options: a touchpad's or a mouse's.
    pub fn apply(&self, device: &mut libinput::Device) {
        let options = if device.config_tap_finger_count() > 0 {
            &self.touchpad
        } else if device.has_capability(DeviceCapability::Pointer) {
            &self.mouse
        } else {
            return;
        };
        let name = String::from(device.name());
        let mut results = Vec::new();
        if let Some(on) = options.tap {
            results.push(("tap", device.config_tap_set_enabled(on)));
        }
        if let Some(on) = options.drag {
            results.push(("drag", device.config_tap_set_drag_enabled(on)));
        }
        if let Some(on) = options.natural_scroll
            && device.config_scroll_has_natural_scroll()
        {
            results.push(("natural_scroll", device.config_scroll_set_natural_scroll_enabled(on)));
        }
        if let Some(on) = options.dwt
            && device.config_dwt_is_available()
        {
            results.push(("dwt", device.config_dwt_set_enabled(on)));
        }
        if let Some(method) = options.click_method
            && device.config_click_methods().contains(&method)
        {
            results.push(("click_method", device.config_click_set_method(method)));
        }
        if let Some(speed) = options.accel_speed
            && device.config_accel_is_available()
        {
            results.push(("accel_speed", device.config_accel_set_speed(speed)));
        }
        for (option, result) in results {
            if let Err(err) = result {
                tracing::warn!(device = %name, "input option {option} not set: {err:?}");
            }
        }
    }
}

impl Keyboard {
    pub fn xkb(&self) -> XkbConfig<'_> {
        XkbConfig {
            layout: &self.layout,
            variant: &self.variant,
            model: &self.model,
            options: (!self.options.is_empty()).then(|| self.options.clone()),
            ..Default::default()
        }
    }
}
