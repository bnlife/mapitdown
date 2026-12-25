// 后端入口：调用 lib::run()。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    maploom_lib::run()
}
