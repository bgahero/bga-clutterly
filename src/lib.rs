//! BGA-Clutterly core library.
//!
//! Scanning, cleaning, safety guards, startup/bloat management, and persistence
//! live here so they can be unit-tested without the GUI.

pub mod bloat;
pub mod categories;
pub mod cleaner;
pub mod cli;
pub mod config;
pub mod diagnostics;
pub mod elevate;
pub mod format;
pub mod fsutil;
pub mod history;
pub mod icon;
pub mod paths;
pub mod process;
pub mod safety;
pub mod scanner;
pub mod scheduler;
pub mod startup;
pub mod system;

pub const APP_NAME: &str = "BGA-Clutterly";
pub const APP_SUBTITLE: &str = "PC Cleaner & Optimizer";
pub const APP_ID: &str = "bga-clutterly";

pub use categories::CategoryId;
pub use cleaner::{clean, CleanOptions, CleanReport};
pub use config::AppConfig;
pub use history::{HistoryLog, HistoryStore};
pub use paths::ScanEnv;
pub use scanner::{scan, ScanReport};
