mod config;
mod server;

fn main() {
    let config = config::parse_config("tally.toml").expect("a config");
    server::start(&config);
}
