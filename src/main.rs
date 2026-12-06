//! Rowowddon: a lightweight World of Warcraft addon manager.

// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> iced::Result {
    rowowddon::app::run()
}
