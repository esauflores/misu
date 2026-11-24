//! The service's settings, read from a small TOML-like file.

use std::collections::HashMap;
use std::fs;

/// What the service runs with.
pub struct Config {
    pub port: u16,
    pub name: String,
    pub counters: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { port: crate::server::DEFAULT_PORT, name: "tally".into(), counters: Vec::new() }
    }
}

/// `key = value` lines; `#` starts a comment.
fn pairs(text: &str) -> HashMap<String, String> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().trim_matches('"').to_string()))
        .collect()
}

/// Reads the config at `path`; keys it doesn't set keep their defaults.
/// Fails only when the file can't be read.
pub fn parse_config(path: &str) -> std::io::Result<Config> {
    let text = fs::read_to_string(path)?;
    let pairs = pairs(&text);
    let mut config = Config::default();
    if let Some(port) = pairs.get("port").and_then(|p| p.parse().ok()) {
        config.port = port;
    }
    if let Some(name) = pairs.get("name") {
        config.name = name.clone();
    }
    if let Some(list) = pairs.get("counters") {
        config.counters = list.split(',').map(|c| c.trim().to_string()).collect();
    }
    Ok(config)
}
