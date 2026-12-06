// Rust 后端组合入口；命令、许可和数据库初始化集中注册。
#[cfg(feature = "desktop")]
mod commands;
pub mod contracts;
#[cfg(feature = "desktop")]
mod drop_import;
#[cfg(feature = "desktop")]
mod import_package;
#[cfg(feature = "desktop")]
mod library;
#[cfg(feature = "desktop")]
mod media;
#[cfg(feature = "desktop")]
mod official;
#[cfg(feature = "desktop")]
mod platform;
#[cfg(feature = "desktop")]
mod shortcuts;
#[cfg(feature = "desktop")]
mod storage;
#[cfg(feature = "desktop")]
mod updates;

#[cfg(feature = "desktop")]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri::{Emitter, Manager};
    // Android 沿用 reqwest 的 rustls 后端，需要在创建 HTTP 客户端前注册加密实现。
    #[cfg(target_os = "android")]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let builder = tauri::Builder::default();
    #[cfg(not(mobile))]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(platform::android_storage());
    builder
        .setup(|app| {
            #[cfg(any(not(debug_assertions), mobile))]
            let directory = app.path().app_local_data_dir()?;
            #[cfg(all(debug_assertions, not(mobile)))]
            let directory = std::env::var_os("FLASHBOX_DEV_LIBRARY_DIR")
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| {
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.work/development")
                });
            let store = storage::Store::open(directory).map_err(|error| error.message)?;
            if !cfg!(target_os = "android") && store.should_seed().map_err(|error| error.message)? {
                let catalog = media::asset(app.handle(), "game-library/catalog.json")
                    .ok_or("平台发行目录缺失")?;
                for id in serde_json::from_slice::<Vec<String>>(&catalog)? {
                    if !library::valid_id(&id) || !id.starts_with("offical-") {
                        return Err("平台游戏编号无效".into());
                    }
                    let path = format!("game-library/{id}");
                    let manifest = media::asset(app.handle(), &format!("{path}/game.json"))
                        .ok_or("平台游戏档案缺失")?;
                    let swf = media::asset(app.handle(), &format!("{path}/game.swf"))
                        .ok_or("平台游戏文件缺失")?;
                    store
                        .with(|library| library.seed(&id, &manifest, &swf))
                        .map_err(|error| error.message)?;
                }
            }
            let settings = store.settings().unwrap_or_else(|error| {
                eprintln!("FlashBox: {}", error.message);
                contracts::Settings::default()
            });
            let app_handle = app.handle().clone();
            let hotkeys = shortcuts::Hotkeys::new(move || {
                #[cfg(not(mobile))]
                {
                    let dispatch = app_handle.clone();
                    let _ = app_handle.run_on_main_thread(move || {
                        if let Some(window) = dispatch.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false)
                                && !window.is_minimized().unwrap_or(false)
                            {
                                let _ = window.emit("flashbox-boss-hide", ());
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.unminimize();
                                let _ = window.set_focus();
                            }
                        }
                    });
                }
                #[cfg(mobile)]
                let _ = &app_handle;
            })
            .map_err(|error| error.message)?;
            if let Err(error) = hotkeys.configure(&settings.boss_key) {
                eprintln!("FlashBox: {}", error.message);
            }
            app.manage(hotkeys);
            app.manage(store);
            app.manage(official::Catalog::default());
            Ok(())
        })
        .on_window_event(drop_import::handle)
        .register_uri_scheme_protocol("flashbox-media", |context, request| {
            media::respond(context.app_handle(), request)
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::list_games,
            official::sync_official_games,
            commands::import_game,
            commands::update_game_metadata,
            commands::set_game_logo,
            commands::set_game_favorite,
            commands::start_game,
            commands::set_game_orientation,
            commands::confirm_game_played,
            commands::stop_game,
            commands::write_game_save,
            commands::get_trainer_panel,
            commands::apply_trainer_action,
            commands::get_settings,
            commands::update_settings,
            commands::capture_shortcut,
            commands::install_game,
            commands::get_locations,
            commands::move_locations,
            commands::reset_settings,
            commands::factory_reset,
            commands::list_save_slots,
            commands::delete_save_slot,
            commands::uninstall_game,
            commands::choose_location,
            commands::open_location,
            #[cfg(not(mobile))]
            updates::check_update,
            #[cfg(not(mobile))]
            updates::install_app_update,
        ])
        .run(tauri::generate_context!())
        .expect("FlashBox 原生运行时启动失败");
}

