//! wm: a scrolling Wayland compositor with several seats and animations per
//! workspace. `main.rs` only starts it; everything lives here so the tests in
//! `tests/` can reach it. The command-line options and the config file are
//! below.

pub mod backend;
pub mod input;
pub mod ipc;
pub mod layout;
pub mod protocols;
pub mod screens;
pub mod session;
pub mod state;

use std::{collections::BTreeMap, path::PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::{
    input::{
        bindings::{self, Bindings},
        settings,
    },
    protocols::decorations::Colors,
};

/// The default configuration: wm's own bindings. A config file's bindings
/// go over these (`null` unbinds a key).
/// wm's exit status after `restart`: the session starts it again.
pub const RESTART_EXIT: u8 = 75;

pub const DEFAULT_CONFIG: &str = include_str!("../config.json");

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    Winit,
    Drm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modifier {
    Alt,
    Super,
}

/// What the command line sets; it goes over the config file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Flags {
    pub backend: Option<Backend>,
    pub modifier: Option<Modifier>,
    pub seats: Option<usize>,
    pub command: Option<String>,
    /// `--config`: must exist. Without it, `$XDG_CONFIG_HOME/wm/config.json`
    /// is read if it is there.
    pub config: Option<PathBuf>,
    /// `--session FILE`: keep the apps with windows listed there (see
    /// `session.rs`).
    pub session: Option<PathBuf>,
    /// `--restore`: start the apps the session file lists first.
    pub restore: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub backend: Backend,
    /// The bindings' modifier (`Mod`): Super on real hardware; nested, Alt,
    /// as the host compositor keeps Super.
    pub modifier: Modifier,
    /// How many seats to start with.
    pub seats: usize,
    /// Reserve workspace 0 for the agent on seat 1.
    pub ai_workspace: bool,
    /// Run at startup (`-c`).
    pub command: Option<String>,
    /// Run at startup, from the config file's `startup`.
    pub startup: Vec<String>,
    /// Exact libinput device names mapped to wm seat indices; others use seat 0.
    pub devices: BTreeMap<String, usize>,
    pub bindings: Bindings,
    /// Seats' pointers and focus borders, and unfocused borders.
    pub colors: Colors,
    /// X11 apps through xwayland-satellite (if it is on PATH).
    pub xwayland: bool,
    /// Keyboard layout and repeat, touchpad and mouse options, focus
    /// following the mouse.
    pub input: settings::InputConfig,
    /// The combos whose bindings run while the session is locked.
    pub locked_bindings: std::collections::HashSet<(bindings::Mods, u32)>,
    /// Each monitor's mode, the screens' order and which are off.
    pub screens: Vec<screens::ScreenConfig>,
    /// Layer surfaces, by namespace, shown on screen but left out of
    /// screenshots, screen captures and shares (notification popups).
    pub uncaptured_layers: Vec<String>,
    /// The file read, if any, and the flags: `reload` reads it again.
    pub path: Option<PathBuf>,
    pub flags: Flags,
}

impl Default for Config {
    fn default() -> Self {
        Config::load(Flags { config: Some(PathBuf::new()), ..Default::default() }).expect("the default config")
    }
}

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Run the compositor.
    Run(Box<Config>),
    /// `wm msg <words…>`: send a command to a running one.
    Msg(Vec<String>),
}

pub const USAGE: &str =
    "usage: wm [--backend winit|drm] [--config FILE] [--mod alt|super] [--seats N] [-c|--command CMD]
          [--session FILE [--restore]]
       wm msg [seat N] COMMAND…   (see `wm msg help`)
The config file (JSON, default ~/.config/wm/config.json):
  {\"modifier\": \"super\", \"seats\": 2, \"startup\": [\"waybar\"],
   \"devices\": {\"USB Keyboard\": 1},
   \"bindings\": {\"Mod+Return\": \"spawn foot\", \"Mod+w\": null},
   \"input\": {\"keyboard\": {\"layout\": \"us\"}, \"touchpad\": {\"tap\": true}},
   \"screens\": [{\"match\": \"eDP-1\", \"mode\": \"1366x768@60\"}],
   \"locked_bindings\": [\"XF86AudioMute\"], \"uncaptured_layers\": [\"notifications\"],
   \"xwayland\": true, \"colors\": {\"seats\": [\"#c1c5dd\", \"#eb5c5c\"], \"inactive\": \"#121318\"}}
Bindings go over wm's own (see config.json in its source); null unbinds.";

fn modifier(name: &str) -> Result<Modifier, String> {
    match name {
        "alt" => Ok(Modifier::Alt),
        "super" => Ok(Modifier::Super),
        other => Err(format!("unknown modifier {other}")),
    }
}

/// The config file wm reads without `--config`.
fn default_path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(dir.join("wm").join("config.json")).filter(|path| path.is_file())
}

/// The config file's keys, each type checked by serde; `colors` and
/// `input` are merged over wm's own before they are read.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct File {
    modifier: Option<Modifier>,
    seats: Option<usize>,
    ai_workspace: bool,
    startup: Vec<String>,
    devices: BTreeMap<String, usize>,
    bindings: BTreeMap<String, Option<String>>,
    colors: Value,
    xwayland: Option<bool>,
    input: Value,
    screens: Option<Value>,
    locked_bindings: Vec<String>,
    uncaptured_layers: Vec<String>,
}

/// A config file: a JSON object (serde would also take a list as a struct).
fn read(source: &str, name: &str) -> Result<File, String> {
    match serde_json::from_str(source).map_err(|err| format!("{name}: {err}"))? {
        value @ Value::Object(_) => File::deserialize(value).map_err(|err| format!("{name}: {err}")),
        _ => Err(format!("{name}: the config must be a JSON object")),
    }
}

/// `over`'s keys over `base`'s, objects key by key.
fn merge(base: &Value, over: &Value) -> Value {
    match (base, over) {
        (Value::Object(a), Value::Object(b)) => {
            let mut map = a.clone();
            for (key, value) in b {
                map.insert(key.clone(), merge(a.get(key).unwrap_or(&Value::Null), value));
            }
            Value::Object(map)
        }
        (_, Value::Null) => base.clone(),
        _ => over.clone(),
    }
}

impl Config {
    pub fn device_seat(&self, name: &str) -> usize {
        self.devices.get(name).copied().unwrap_or(0)
    }

    /// The defaults, then the config file, then the flags. An empty
    /// `--config` path reads no file.
    pub fn load(flags: Flags) -> Result<Config, String> {
        let path = match &flags.config {
            Some(path) if path.as_os_str().is_empty() => None,
            Some(path) => Some(path.clone()),
            None => default_path(),
        };
        let name = path.as_ref().map_or("config".into(), |p| p.display().to_string());
        let source = match &path {
            Some(path) => std::fs::read_to_string(path).map_err(|err| format!("{name}: {err}"))?,
            None => "{}".into(),
        };
        let file = read(&source, &name)?;
        let defaults = read(DEFAULT_CONFIG, "config.json")?;

        let backend = flags.backend.unwrap_or_default();
        let fallback = if backend == Backend::Drm { Modifier::Super } else { Modifier::Alt };
        let modifier = flags.modifier.or(file.modifier).unwrap_or(fallback);
        let seats = flags.seats.or(file.seats).unwrap_or(2);
        if seats < 1 {
            return Err("seats must be a number from 1".into());
        }
        if file.ai_workspace && seats < 2 {
            return Err("ai_workspace needs at least two seats".into());
        }
        if let Some((name, _)) = file.devices.iter().find(|(name, seat)| **seat >= seats || name.trim().is_empty()) {
            return Err(format!("device {name:?} needs a name and a seat index below {seats}"));
        }

        // wm's own bindings, then the file's over them; two spellings of one
        // key: the later replaces the earlier, and null unbinds.
        let mut specs: BTreeMap<String, String> = BTreeMap::new();
        for (combo, commands) in defaults.bindings.iter().chain(&file.bindings) {
            let key = bindings::combo_key(combo, modifier)?;
            specs.retain(|c, _| bindings::combo_key(c, modifier).ok() != Some(key));
            if let Some(commands) = commands {
                specs.insert(combo.clone(), commands.clone());
            }
        }
        let bindings = Bindings::new(specs.iter().map(|(c, a)| (c.as_str(), a.as_str())), modifier)?;
        let locked_bindings = defaults
            .locked_bindings
            .iter()
            .chain(&file.locked_bindings)
            .map(|combo| bindings::combo_key(combo, modifier))
            .collect::<Result<_, _>>()?;

        // wm's own colors and input settings, then the file's over them.
        let colors =
            Colors::deserialize(merge(&defaults.colors, &file.colors)).map_err(|err| format!("colors: {err}"))?;
        let input = settings::InputConfig::deserialize(merge(&defaults.input, &file.input))
            .map_err(|err| format!("input: {err}"))?
            .check()?;
        let screens = file.screens.as_ref().map(screens::parse).transpose()?.unwrap_or_default();

        Ok(Config {
            backend,
            modifier,
            seats,
            ai_workspace: file.ai_workspace,
            command: flags.command.clone(),
            startup: file.startup,
            devices: file.devices,
            bindings,
            colors,
            xwayland: file.xwayland.unwrap_or(true),
            input,
            locked_bindings,
            screens,
            uncaptured_layers: file.uncaptured_layers,
            path,
            flags,
        })
    }

    pub fn from_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
        let mut args = args.into_iter().peekable();
        if args.peek().map(String::as_str) == Some("msg") {
            return Ok(Command::Msg(args.skip(1).collect()));
        }
        let mut flags = Flags::default();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value\n{USAGE}"));
            match arg.as_str() {
                "--backend" => {
                    flags.backend = Some(match value()?.as_str() {
                        "winit" => Backend::Winit,
                        "drm" => Backend::Drm,
                        other => return Err(format!("unknown backend {other}\n{USAGE}")),
                    })
                }
                "--config" => flags.config = Some(PathBuf::from(value()?)).filter(|p| !p.as_os_str().is_empty()),
                "--mod" => flags.modifier = Some(modifier(&value()?).map_err(|err| format!("{err}\n{USAGE}"))?),
                "--seats" => match value()?.parse() {
                    Ok(n) if n >= 1 => flags.seats = Some(n),
                    _ => return Err(format!("--seats takes a number from 1\n{USAGE}")),
                },
                "-c" | "--command" => flags.command = Some(value()?),
                "--session" => flags.session = Some(PathBuf::from(value()?)),
                "--restore" => flags.restore = true,
                "-h" | "--help" => return Err(USAGE.into()),
                other => return Err(format!("unknown option {other}\n{USAGE}")),
            }
        }
        if flags.restore && flags.session.is_none() {
            return Err(format!("--restore needs --session FILE\n{USAGE}"));
        }
        Ok(Command::Run(Box::new(Config::load(flags)?)))
    }
}
