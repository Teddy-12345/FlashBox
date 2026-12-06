// Tauri 调用入口，文件导入使用有界二进制载荷。
use crate::{
    contracts::*,
    library::{failure, ImportHeader, MAX_SWF},
    storage::Store,
};
use tauri::{
    ipc::{InvokeBody, Request},
    State,
};

#[tauri::command]
pub fn get_app_info() -> AppInfo {
    AppInfo {
        name: "FlashBox",
        version: env!("CARGO_PKG_VERSION"),
        api_version: 3,
    }
}
#[tauri::command]
pub fn list_games(
    app: tauri::AppHandle,
    library: State<'_, Store>,
    catalog: State<'_, crate::official::Catalog>,
) -> AppResult<Vec<LibraryGame>> {
    let mut bundled = crate::media::asset(&app, "game-library/catalog.json")
        .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
        .unwrap_or_default();
    let mut games = library.with(|library| library.list())?;
    if cfg!(target_os = "android") {
        games.retain(|game| game.namespace == "offical");
        bundled.clear();
    }
    catalog.merge(games, &bundled)
}
fn packet<'a>(request: &'a Request<'_>, limit: usize) -> AppResult<(&'a [u8], &'a [u8])> {
    let bad = || failure("INVALID_IMPORT", "导入文件或附带信息无效");
    let InvokeBody::Raw(raw) = request.body() else {
        return Err(bad());
    };
    let length = u32::from_le_bytes(
        raw.get(..4)
            .ok_or_else(bad)?
            .try_into()
            .map_err(|_| bad())?,
    ) as usize;
    if length > 8192 || raw.len() > limit + 8196 {
        return Err(bad());
    }
    Ok((
        raw.get(4..4 + length).ok_or_else(bad)?,
        raw.get(4 + length..).ok_or_else(bad)?,
    ))
}
#[tauri::command]
pub fn import_game(library: State<'_, Store>, request: Request<'_>) -> AppResult<LibraryGame> {
    if cfg!(target_os = "android") {
        return Err(failure("READ_ONLY", "Android 仅支持从平台安装游戏"));
    }
    let (header, data) = packet(&request, MAX_SWF)?;
    let header: ImportHeader =
        serde_json::from_slice(header).map_err(|_| failure("INVALID_IMPORT", "导入信息无效"))?;
    crate::import_package::import(&library, header, data)
}
#[tauri::command]
pub fn set_game_logo(library: State<'_, Store>, request: Request<'_>) -> AppResult<()> {
    let (header, data) = packet(&request, 4 * 1024 * 1024)?;
    let request: GameRequest =
        serde_json::from_slice(header).map_err(|_| failure("INVALID_IMPORT", "图标信息无效"))?;
    library.with(|library| library.set_logo(&request.game_id, data))
}
#[tauri::command]
pub fn update_game_metadata(library: State<'_, Store>, request: MetadataRequest) -> AppResult<()> {
    library.with(|library| library.update_metadata(request))
}
#[tauri::command]
pub fn set_game_favorite(library: State<'_, Store>, request: FavoriteRequest) -> AppResult<()> {
    library.with(|library| library.favorite(request))
}
#[tauri::command]
pub fn start_game(library: State<'_, Store>, request: GameRequest) -> AppResult<PlaybackSession> {
    if cfg!(target_os = "android") && !request.game_id.starts_with("offical-") {
        return Err(failure("READ_ONLY", "Android 仅支持平台游戏"));
    }
    library.with(|library| library.start(&request.game_id))
}
#[tauri::command]
pub fn confirm_game_played(library: State<'_, Store>, request: SessionRequest) -> AppResult<()> {
    library.with(|library| library.mark_played(request))
}
#[tauri::command]
pub fn stop_game(library: State<'_, Store>, request: SessionRequest) -> AppResult<()> {
    library.with(|library| library.stop(request))
}
#[tauri::command]
pub fn write_game_save(library: State<'_, Store>, request: SaveWriteRequest) -> AppResult<()> {
    library.with(|library| library.write_save(request))
}
#[tauri::command]
pub fn get_trainer_panel(request: GameRequest) -> AppResult<Option<TrainerPanel>> {
    let _ = request;
    Ok(None)
}
#[tauri::command]
pub fn apply_trainer_action(request: TrainerAction) -> AppResult<()> {
    let _ = request;
    pending()
}
#[tauri::command]
pub fn get_settings(store: State<'_, Store>) -> AppResult<Settings> {
    store.settings()
}
#[tauri::command]
pub fn update_settings(
    store: State<'_, Store>,
    hotkeys: State<'_, crate::shortcuts::Hotkeys>,
    request: Settings,
) -> AppResult<Settings> {
    let keys = [
        &request.boss_key,
        &request.fullscreen_key,
        &request.pause_key,
    ];
    let allowed = |key: &str| {
        matches!(key, "PageUp" | "PageDown" | "ArrowUp" | "ArrowDown")
            || matches!(
                key.as_bytes(),
                [b'K', b'e', b'y', b'A'..=b'Z'] | [b'D', b'i', b'g', b'i', b't', b'0'..=b'9']
            )
            || key
                .strip_prefix('F')
                .and_then(|number| number.parse::<u8>().ok())
                .is_some_and(|number| (2..=12).contains(&number) && format!("F{number}") == key)
    };
    if keys.iter().any(|key| !allowed(key))
        || keys[0] == keys[1]
        || keys[0] == keys[2]
        || keys[1] == keys[2]
    {
        return Err(failure("SHORTCUT", "请选择三个不同的有效单键"));
    }
    let old = store.settings()?;
    let changed = old.boss_key != request.boss_key;
    if changed {
        hotkeys.configure(&request.boss_key)?;
    }
    store.set_settings(request).inspect_err(|_| {
        if changed {
            let _ = hotkeys.configure(&old.boss_key);
        }
    })
}
#[tauri::command]
pub fn capture_shortcut(
    hotkeys: State<'_, crate::shortcuts::Hotkeys>,
    request: bool,
) -> AppResult<()> {
    hotkeys.suspend(request)
}
#[tauri::command]
pub async fn install_game(
    app: tauri::AppHandle,
    store: State<'_, Store>,
    request: GameRequest,
    remote: State<'_, crate::official::Catalog>,
) -> AppResult<()> {
    let id = &request.game_id;
    if !id.starts_with("offical-") || !crate::library::valid_id(id) {
        return Err(failure("NOT_IMPLEMENTED", "该游戏没有可用的下载来源"));
    }
    let catalog = crate::media::asset(&app, "game-library/catalog.json")
        .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
        .unwrap_or_default();
    if cfg!(target_os = "android") || !catalog.contains(id) {
        return remote.install(&app, &store, id).await;
    }
    let prefix = format!("game-library/{id}");
    let missing = || failure("NOT_AVAILABLE", "内置发行包缺失");
    let manifest = crate::media::asset(&app, &format!("{prefix}/game.json")).ok_or_else(missing)?;
    let swf = crate::media::asset(&app, &format!("{prefix}/game.swf")).ok_or_else(missing)?;
    store.with(|library| library.install_seed(id, &manifest, &swf, false))
}
#[tauri::command]
pub fn get_locations(store: State<'_, Store>) -> AppResult<Locations> {
    store.locations()
}
#[tauri::command]
pub async fn move_locations(store: State<'_, Store>, request: Locations) -> AppResult<Locations> {
    store.move_locations(request)
}
#[tauri::command]
pub async fn reset_settings(
    store: State<'_, Store>,
    hotkeys: State<'_, crate::shortcuts::Hotkeys>,
) -> AppResult<Locations> {
    reset_hotkey(&store, &hotkeys, || store.reset_settings())
}
#[tauri::command]
pub async fn factory_reset(
    store: State<'_, Store>,
    hotkeys: State<'_, crate::shortcuts::Hotkeys>,
) -> AppResult<()> {
    reset_hotkey(&store, &hotkeys, || store.factory_reset())
}
fn reset_hotkey<T>(
    store: &Store,
    hotkeys: &crate::shortcuts::Hotkeys,
    reset: impl FnOnce() -> AppResult<T>,
) -> AppResult<T> {
    let old = store.settings()?;
    hotkeys.configure(&Settings::default().boss_key)?;
    reset().inspect_err(|_| {
        let _ = hotkeys.configure(&old.boss_key);
    })
}
#[tauri::command]
pub fn list_save_slots(store: State<'_, Store>, request: GameRequest) -> AppResult<Vec<SaveSlot>> {
    store.with(|library| library.slots(&request.game_id))
}
#[tauri::command]
pub fn delete_save_slot(store: State<'_, Store>, request: DeleteSaveRequest) -> AppResult<()> {
    store.with(|library| library.delete_save(request))
}
#[tauri::command]
pub async fn uninstall_game(store: State<'_, Store>, request: UninstallRequest) -> AppResult<()> {
    store.with(|library| library.uninstall(request))
}
#[tauri::command]
pub async fn choose_location(
    store: State<'_, Store>,
    request: LocationKind,
) -> AppResult<Option<std::path::PathBuf>> {
    let paths = store.locations()?;
    let path = match request {
        LocationKind::Data => paths.data_parent,
        LocationKind::Download => paths.download_parent,
    };
    crate::platform::choose_folder(&path)
}
#[tauri::command]
pub fn open_location(
    app: tauri::AppHandle,
    store: State<'_, Store>,
    request: OpenLocationRequest,
) -> AppResult<()> {
    #[cfg(target_os = "android")]
    {
        let _ = store;
        if request.selected.is_some() {
            return Err(failure("INVALID_PATH", "安卓存储地址由系统固定。"));
        }
        return crate::platform::open_android_folder(&app, request.kind);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        let paths = store.locations()?;
        let current = match request.kind {
            LocationKind::Data => paths.data_parent,
            LocationKind::Download => paths.download_parent,
        };
        let path = request
            .selected
            .unwrap_or(current)
            .canonicalize()
            .ok()
            .filter(|path| path.is_dir())
            .ok_or_else(|| failure("INVALID_PATH", "目录不存在或无法访问。"))?;
        crate::platform::open_folder(&path)
    }
}

#[tauri::command]
pub async fn set_game_orientation(
    app: tauri::AppHandle,
    request: GameOrientationRequest,
) -> AppResult<()> {
    #[cfg(target_os = "android")]
    return crate::platform::game_orientation(&app, request.landscape);
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, request.landscape);
        Err(failure("NOT_IMPLEMENTED", "当前平台不需要切换游戏方向"))
    }
}



