// Em versões de release, não abre uma janela de console junto da Central.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    central_app::run();
}
