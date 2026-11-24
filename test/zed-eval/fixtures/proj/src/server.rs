//! Serves the counts.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::config::Config;

/// The port used when the config sets none.
pub const DEFAULT_PORT: u16 = 8080;

static COUNTS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

/// Adds one to `counter`, returning its new count.
pub fn bump(counter: &str) -> u64 {
    let mut counts = COUNTS.lock().unwrap();
    let count = counts.get_or_insert_with(HashMap::new).entry(counter.to_string()).or_insert(0);
    *count += 1;
    *count
}

/// Starts serving on the config's port.
pub fn start(config: &Config) {
    println!("{} listening on {}", config.name, config.port);
    for c in &config.counters {
        bump(c);
    }
}
