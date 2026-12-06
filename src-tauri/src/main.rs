// Windows 原生程序入口，调试构建保留控制台诊断。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    flashbox_lib::run();
}
