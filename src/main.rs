#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use clap::Parser;
use bga_clutterly::cli::{self, Cli};

mod ui;

fn main() {
    bga_clutterly::diagnostics::install_panic_hook();
    let cli = Cli::parse();
    if cli.is_headless() {
        bga_clutterly::elevate::attach_parent_console();
        std::process::exit(cli::run(cli));
    }
    if let Err(err) = ui::run() {
        bga_clutterly::diagnostics::log_error(&format!("GUI failed to start: {err}"));
        eprintln!("BGA-Clutterly failed to start: {err}");
        std::process::exit(1);
    }
}
