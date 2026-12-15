//! `mumina-desktop` executable: the client itself is the `mumina_desktop` library.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    mumina_desktop::run();
}
