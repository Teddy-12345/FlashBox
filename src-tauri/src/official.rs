// 每日平台目录缓存、安装标识以及按需下载。
use crate::{
    contracts::*,
    library::{failure, valid_id, MAX_SWF},
    storage::{atomic_json, Store},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::Mutex, time::Duration};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

const ROOT: &str = "http://teddy-personal.cloud:22830/updates/flashbox";

#[derive(Clone, Deserialize, Serialize)]
struct Entry {
    id: String,
    title: String,
    bytes: usize,
    sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct InformationPack {
    schema_version: u32,
    games: Vec<Entry>,
}

#[derive(Default)]
pub struct Catalog(Mutex<BTreeMap<String, Entry>>);

fn unavailable() -> AppError {
    failure("CATALOG_UNAVAILABLE", "暂时无法连接游戏服务器")
}

fn client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(120))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| unavailable())
}

async fn fetch(request: reqwest::RequestBuilder, limit: usize) -> AppResult<Vec<u8>> {
    let mut response = request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| unavailable())?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| unavailable())? {
        if bytes.len() + chunk.len() > limit {
            return Err(unavailable());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn cache_root(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| unavailable())?
        .join("official-sync");
    fs::create_dir_all(&dir).map_err(|_| unavailable())?;
    Ok(dir)
}

fn parse(bytes: &[u8]) -> AppResult<InformationPack> {
    let pack: InformationPack = serde_json::from_slice(bytes).map_err(|_| unavailable())?;
    if pack.schema_version != 1
        || pack.games.len() > 500
        || pack.games.iter().any(|entry| {
            !entry.id.starts_with("offical-")
                || !valid_id(&entry.id)
                || entry.bytes == 0
                || entry.bytes > MAX_SWF
        })
    {
        return Err(unavailable());
    }
    Ok(pack)
}

#[tauri::command]
pub async fn sync_official_games(
    app: AppHandle,
    catalog: State<'_, Catalog>,
    request: String,
) -> AppResult<()> {
    if request.len() != 8 || !request.bytes().all(|c| c.is_ascii_digit()) {
        return Err(unavailable());
    }
    let root = cache_root(&app)?;
    let cache = root.join("catalog.json");
    let marker = root.join("last-attempt.json");
    {
        let mut entries = catalog.0.lock().map_err(|_| unavailable())?;
        let cached = fs::read(&cache)
            .map_err(|_| unavailable())
            .and_then(|bytes| parse(&bytes));
        let has_cache = cached.is_ok();
        if let Ok(pack) = cached {
            *entries = pack
                .games
                .into_iter()
                .map(|entry| (entry.id.clone(), entry))
                .collect();
        }
        let previous = fs::read(&marker)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<String>(&bytes).ok());
        if has_cache && previous.as_deref() == Some(request.as_str()) {
            return Ok(());
        }
    }

    let bytes = fetch(
        client()?
            .get(format!("{ROOT}/catalog.json"))
            .timeout(Duration::from_secs(12)),
        256 * 1024,
    )
    .await?;
    let pack = parse(&bytes)?;
    let mut entries = catalog.0.lock().map_err(|_| unavailable())?;
    atomic_json(&cache, &pack)?;
    atomic_json(&marker, &request)?;
    *entries = pack
        .games
        .into_iter()
        .map(|entry| (entry.id.clone(), entry))
        .collect();
    Ok(())
}

impl Entry {
    fn metadata(&self) -> GameMetadata {
        GameMetadata {
            title: self.title.clone(),
            description: String::new(),
            genre: String::new(),
            controls: vec![],
            variant: GameVariant {
                kind: VariantKind::Original,
                label: String::new(),
            },
        }
    }
}

impl Catalog {
    pub fn merge(
        &self,
        mut local: Vec<LibraryGame>,
        bundled: &[String],
    ) -> AppResult<Vec<LibraryGame>> {
        let remote = self.0.lock().map_err(|_| unavailable())?;
        local.retain(|game| {
            game.namespace != "offical"
                || game.installed
                || bundled.contains(&game.id)
                || remote.contains_key(&game.id)
        });
        for (id, entry) in remote.iter() {
            if let Some(game) = local.iter_mut().find(|game| game.id == *id) {
                if !game.installed {
                    game.metadata = entry.metadata();
                }
            } else {
                local.push(LibraryGame {
                    installed: false,
                    id: id.clone(),
                    namespace: "offical".into(),
                    metadata: entry.metadata(),
                    favorite: false,
                    playable: false,
                    logo_url: None,
                    screenshot_urls: vec![],
                    last_played_at: None,
                });
            }
        }
        Ok(local)
    }

    pub async fn install(&self, app: &AppHandle, store: &Store, id: &str) -> AppResult<()> {
        let entry = self
            .0
            .lock()
            .map_err(|_| unavailable())?
            .get(id)
            .cloned()
            .ok_or_else(unavailable)?;
        let identity = cache_root(app)?.join("installation.json");
        let installation = {
            let _lock = self.0.lock().map_err(|_| unavailable())?;
            match fs::read(&identity) {
                Ok(bytes) => serde_json::from_slice::<Uuid>(&bytes).map_err(|_| unavailable())?,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    let id = Uuid::new_v4();
                    atomic_json(&identity, &id)?;
                    id
                }
                Err(_) => return Err(unavailable()),
            }
        };
        let swf = fetch(
            client()?
                .post(format!("{ROOT}/download"))
                .json(&serde_json::json!({
                    "installation": installation, "id": id, "sha256": entry.sha256,
                })),
            entry.bytes,
        )
        .await?;
        if swf.len() != entry.bytes || format!("{:x}", Sha256::digest(&swf)) != entry.sha256 {
            return Err(failure("INVALID_PACKAGE", "下载文件校验失败"));
        }
        if swf.starts_with(b"PK") {
            return crate::import_package::install_official(store, id, entry.title, &swf);
        }
        let mut manifest = serde_json::to_value(entry.metadata()).map_err(|_| unavailable())?;
        manifest["id"] = id.into();
        manifest["bytes"] = entry.bytes.into();
        manifest["sha256"] = entry.sha256.into();
        manifest["screenshots"] = serde_json::json!([]);
        let manifest = serde_json::to_vec(&manifest).map_err(|_| unavailable())?;
        store.with(|library| library.install_seed(id, &manifest, &swf, false))
    }
}
