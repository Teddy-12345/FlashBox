// 跨进程 DTO；使用 camelCase，与 TypeScript 接口保持一致。
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub api_version: u32,
}

#[derive(Serialize)]
pub struct AppRelease {
    pub version: String,
    pub title: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
}
pub type AppResult<T> = Result<T, AppError>;

#[derive(Deserialize)]
pub struct GameOrientationRequest {
    pub landscape: bool,
}
pub fn pending<T>() -> AppResult<T> {
    Err(AppError {
        code: "NOT_IMPLEMENTED",
        message: "接口已预留，业务能力尚未实现".into(),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameRequest {
    pub game_id: String,
}
#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TrainerControlKind {
    Toggle,
    Number,
    Action,
}
#[derive(Serialize)]
pub struct TrainerControl {
    pub id: String,
    pub label: String,
    pub kind: TrainerControlKind,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainerPanel {
    pub game_id: String,
    pub resource_hash: String,
    pub controls: Vec<TrainerControl>,
}
#[derive(Deserialize)]
#[serde(untagged)]
pub enum TrainerValue {
    Toggle(bool),
    Number(f64),
    Action(()),
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainerAction {
    pub game_id: String,
    pub control_id: String,
    pub value: TrainerValue,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub pause_in_background: bool,
    pub boss_key: String,
    pub fullscreen_key: String,
    pub pause_key: String,
    pub theme: Theme,
}
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            pause_in_background: true,
            boss_key: "F11".into(),
            fullscreen_key: "F12".into(),
            pause_key: "F10".into(),
            theme: Theme::System,
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Locations {
    pub data_parent: std::path::PathBuf,
    pub download_parent: std::path::PathBuf,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocationKind {
    Data,
    Download,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenLocationRequest {
    pub kind: LocationKind,
    pub selected: Option<std::path::PathBuf>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UninstallRequest {
    pub game_id: String,
    pub delete_saves: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeleteSaveRequest {
    pub game_id: String,
    pub key: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSlot {
    pub key: String,
    pub label: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ipc_contract_preserves_field_names_and_rejects_unknown_fields() {
        let value = serde_json::to_value(Settings {
            pause_in_background: true,
            theme: Theme::System,
            ..Settings::default()
        })
        .unwrap();
        assert_eq!(value["pauseInBackground"], true);
        let legacy: Settings =
            serde_json::from_str(r#"{"theme":"dark","pauseInBackground":false}"#).unwrap();
        assert_eq!(
            [
                legacy.boss_key.as_str(),
                legacy.fullscreen_key.as_str(),
                legacy.pause_key.as_str()
            ],
            ["F11", "F12", "F10"]
        );
        assert!(!legacy.pause_in_background);
        assert!(
            serde_json::from_str::<GameRequest>(r#"{"gameId":"a","path":"unexpected"}"#).is_err()
        );
        assert!(serde_json::from_str::<TrainerAction>(
            r#"{"gameId":"a","controlId":"b","value":"script"}"#
        )
        .is_err());
    }
    #[test]
    fn placeholder_returns_structured_error() {
        assert_eq!(pending::<()>().unwrap_err().code, "NOT_IMPLEMENTED");
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameControl {
    pub input: String,
    pub action: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VariantKind {
    Original,
    Invincible,
    Modified,
    Completed,
    Other,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameVariant {
    pub kind: VariantKind,
    pub label: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMetadata {
    pub title: String,
    pub description: String,
    pub genre: String,
    pub controls: Vec<GameControl>,
    pub variant: GameVariant,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryGame {
    pub id: String,
    pub namespace: String,
    #[serde(flatten)]
    pub metadata: GameMetadata,
    pub favorite: bool,
    pub installed: bool,
    pub playable: bool,
    pub logo_url: Option<String>,
    pub screenshot_urls: Vec<String>,
    pub last_played_at: Option<i64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MetadataRequest {
    pub game_id: String,
    pub metadata: GameMetadata,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FavoriteRequest {
    pub game_id: String,
    pub favorite: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRequest {
    pub game_id: String,
    pub session_id: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSession {
    pub session_id: String,
    pub frame_url: String,
    pub game_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_base: Option<String>,
    pub saves: std::collections::BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SaveWriteRequest {
    pub game_id: String,
    pub session_id: String,
    pub key: String,
    pub data: Option<String>,
}
