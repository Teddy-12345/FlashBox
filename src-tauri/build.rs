// 仅桌面构建时执行 Tauri 资源与权限生成。
fn main() {
    println!("cargo:rerun-if-changed=../assets/native");
    #[cfg(feature = "desktop")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "get_app_info",
            "list_games",
            "sync_official_games",
            "import_game",
            "update_game_metadata",
            "set_game_logo",
            "set_game_favorite",
            "start_game",
            "set_game_orientation",
            "confirm_game_played",
            "stop_game",
            "write_game_save",
            "get_trainer_panel",
            "apply_trainer_action",
            "get_settings",
            "update_settings",
            "capture_shortcut",
            "install_game",
            "get_locations",
            "move_locations",
            "reset_settings",
            "factory_reset",
            "list_save_slots",
            "delete_save_slot",
            "uninstall_game",
            "choose_location",
            "open_location",
            "check_update",
            "install_app_update",
        ]),
    ))
    .expect("Tauri 配置与权限生成失败");
}
