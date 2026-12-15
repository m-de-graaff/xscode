// Release builds are GUI programs: no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ui::run();
}
