// 通过 Teddy-personal 读取提示模板，通过 Tauri 发行清单检查版本。
#![cfg(not(mobile))]
use crate::{
    contracts::{AppRelease, AppResult},
    library::failure,
};
use serde::Deserialize;
use std::time::Duration;
use tauri_plugin_updater::UpdaterExt;

const POLICY: &str = "http://teddy-personal.cloud:22830/updates/flashbox-windows.json";

#[derive(Deserialize)]
struct UpdatePolicy {
    channel: String,
    title: String,
    message: String,
    enabled: bool,
}

async fn read_policy() -> Option<UpdatePolicy> {
    let policy: UpdatePolicy = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?
        .get(POLICY)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    (policy.channel == "flashbox-windows").then_some(policy)
}

#[cfg(not(mobile))]
#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> AppResult<Option<AppRelease>> {
    let policy = read_policy().await;
    if policy.as_ref().is_some_and(|value| !value.enabled) {
        return Err(failure("UPDATE_DISABLED", "官网已暂停 FlashBox 更新。"));
    }
    let updater = configured_updater(&app)?;
    let update = updater.check().await.map_err(|error| {
        eprintln!("FlashBox update: {error}");
        failure("UPDATE_ERROR", "暂时无法检查更新。")
    })?;
    Ok(update.map(|release| {
        let notes: String = release
            .body
            .unwrap_or_default()
            .chars()
            .take(12_000)
            .collect();
        let (title, template) = policy
            .map(|value| (value.title, value.message))
            .unwrap_or_else(|| ("发现新版本".into(), "{product} {version}\n{notes}".into()));
        let message = template
            .replace("{product}", "FlashBox")
            .replace("{version}", &release.version)
            .replace("{notes}", &notes);
        AppRelease {
            version: release.version,
            title,
            message,
        }
    }))
}

#[cfg(not(mobile))]
fn configured_updater(app: &tauri::AppHandle) -> AppResult<tauri_plugin_updater::Updater> {
    let key = option_env!("FLASHBOX_UPDATE_PUBLIC_KEY")
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| {
            failure(
                "UPDATE_UNCONFIGURED",
                "FlashBox 的发行通道尚未配置签名公钥。",
            )
        })?;
    let endpoint = option_env!("FLASHBOX_UPDATE_ENDPOINT")
        .unwrap_or("http://teddy-personal.cloud:22830/files/flashbox/windows/latest.json")
        .parse()
        .map_err(|_| failure("UPDATE_UNCONFIGURED", "更新通道地址无效。"))?;
    app.updater_builder()
        .pubkey(key)
        .endpoints(vec![endpoint])
        .map_err(|_| failure("UPDATE_UNCONFIGURED", "更新通道地址无效。"))?
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| failure("UPDATE_UNCONFIGURED", "更新通道配置无效。"))
}

#[cfg(not(mobile))]
#[tauri::command]
pub async fn install_app_update(app: tauri::AppHandle, version: String) -> AppResult<()> {
    if read_policy().await.is_some_and(|value| !value.enabled) {
        return Err(failure("UPDATE_DISABLED", "官网已暂停 FlashBox 更新。"));
    }
    let release = configured_updater(&app)?
        .check()
        .await
        .ok()
        .flatten()
        .filter(|release| release.version == version)
        .ok_or_else(|| failure("UPDATE_ERROR", "该更新已不可用，请重新检查。"))?;
    release
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|_| failure("UPDATE_ERROR", "下载或签名校验失败，未安装更新。"))
}
