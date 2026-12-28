#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    desktop_core::start(desktop_core::product::Product::Reader);
}
