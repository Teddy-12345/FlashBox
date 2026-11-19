// 桌面原生文件夹选择与系统文件管理器入口。
use crate::{contracts::AppResult, library::failure};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(target_os = "windows")]
pub fn choose_folder(path: &Path) -> AppResult<Option<PathBuf>> {
    use std::os::windows::process::CommandExt;
    let script = r#"
        Add-Type -AssemblyName System.Windows.Forms
        [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
        $owner = [Windows.Forms.Form]::new()
        $owner.TopMost = $true
        $owner.ShowInTaskbar = $false
        $owner.Opacity = 0
        $owner.Show()
        try {
            $picker = [Windows.Forms.FolderBrowserDialog]::new()
            $picker.Description = 'FlashBox'
            $picker.SelectedPath = $env:FLASHBOX_DIALOG_PARENT
            if ($picker.ShowDialog($owner) -eq [Windows.Forms.DialogResult]::OK) {
                [Console]::Write($picker.SelectedPath)
            }
        } finally { $owner.Dispose() }
    "#;
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .env("FLASHBOX_DIALOG_PARENT", shell_path(path))
        .creation_flags(0x08000000)
        .output()
        .map_err(|_| failure("DIALOG_ERROR", "无法打开目录选择器。"))?;
    if !output.status.success() {
        return Err(failure("DIALOG_ERROR", "目录选择失败。"));
    }
    let value =
        String::from_utf8(output.stdout).map_err(|_| failure("DIALOG_ERROR", "目录路径无效。"))?;
    Ok((!value.is_empty()).then(|| PathBuf::from(value)))
}

#[cfg(not(target_os = "windows"))]
pub fn choose_folder(_path: &Path) -> AppResult<Option<PathBuf>> {
    Err(failure("NOT_IMPLEMENTED", "当前平台尚未接入目录选择器。"))
}

#[cfg(windows)]
fn shell_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        PathBuf::from(local)
    } else {
        path.to_owned()
    }
}

pub fn open_folder(path: &Path) -> AppResult<()> {
    let tool = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    #[cfg(windows)]
    let path = shell_path(path);
    Command::new(tool)
        .arg(path)
        .spawn()
        .map_err(|_| failure("OPEN_FOLDER", "无法打开此目录。"))?;
    Ok(())
}

#[cfg(target_os = "android")]
struct AndroidStorage(tauri::plugin::PluginHandle<tauri::Wry>);

#[cfg(target_os = "android")]
pub fn android_storage() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri::Manager;
    tauri::plugin::Builder::new("flashbox-storage")
        .setup(|app, api| {
            let handle =
                api.register_android_plugin("org.flashbox.desktop", "FlashBoxStoragePlugin")?;
            app.manage(AndroidStorage(handle));
            Ok(())
        })
        .build()
}

#[cfg(target_os = "android")]
pub fn open_android_folder(
    app: &tauri::AppHandle,
    kind: crate::contracts::LocationKind,
) -> AppResult<()> {
    use tauri::Manager;
    let directory = match kind {
        crate::contracts::LocationKind::Data => "data",
        crate::contracts::LocationKind::Download => "downloads",
    };
    app.state::<AndroidStorage>()
        .0
        .run_mobile_plugin::<()>("open", serde_json::json!({ "directory": directory }))
        .map_err(|error| {
            eprintln!("FlashBox Android storage: {error}");
            failure("OPEN_FOLDER", "无法打开系统文件选择器。")
        })
}

#[cfg(target_os = "android")]
pub fn game_orientation(app: &tauri::AppHandle, landscape: bool) -> AppResult<()> {
    use tauri::Manager;
    app.state::<AndroidStorage>()
        .0
        .run_mobile_plugin::<()>(
            "gameOrientation",
            serde_json::json!({ "landscape": landscape }),
        )
        .map_err(|_| failure("ORIENTATION", "无法切换屏幕方向"))
}
