// SQLite 管理游戏档案和存档；SWF 与图像由文件系统及只读资源协议提供。
use crate::contracts::*;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

pub const MAX_SWF: usize = 64 * 1024 * 1024;
const MAX_SAVE: usize = 3 * 1024 * 1024;
const MAX_SLOT: usize = 512 * 1024;
type Saves = BTreeMap<String, String>;

pub struct Library {
    db: Mutex<Connection>,
    downloads: PathBuf,
    session_prefix: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportHeader {
    pub game_id: Option<String>,
    pub title: String,
}

#[derive(Deserialize)]
struct Seed {
    id: Option<String>,
    sha256: String,
    bytes: usize,
    logo: Option<String>,
    screenshots: Vec<String>,
    #[serde(flatten)]
    metadata: GameMetadata,
}

pub fn failure(code: &'static str, message: &str) -> AppError {
    AppError {
        code,
        message: message.into(),
    }
}
fn internal(error: impl std::fmt::Display) -> AppError {
    eprintln!("FlashBox library: {error}");
    failure("STORAGE_ERROR", "本地游戏库读写失败")
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
fn fresh_id() -> String {
    Uuid::new_v4().simple().to_string()
}
pub fn valid_id(id: &str) -> bool {
    let Some((namespace, suffix)) = id.split_once('-') else {
        return false;
    };
    matches!(namespace, "offical" | "user")
        && (1..=64).contains(&suffix.len())
        && suffix
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
fn user_id(id: &str) -> AppResult<()> {
    if valid_id(id) && id.starts_with("user-") {
        Ok(())
    } else {
        Err(failure("READ_ONLY", "平台档案由发行清单维护"))
    }
}
fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub fn valid_image(name: &str) -> bool {
    if matches!(name, "logo.png" | "logo.jpg" | "logo.webp") {
        return true;
    }
    name.strip_prefix("screenshot-")
        .and_then(|suffix| suffix.strip_suffix(".png"))
        .is_some_and(|index| {
            (1..=4).contains(&index.len()) && index.bytes().all(|byte| byte.is_ascii_digit())
        })
}

pub(crate) const MAX_RESOURCES: usize = 24;
pub(crate) const MAX_RESOURCE: usize = 512 * 1024;

pub(crate) fn valid_resource(path: &str) -> bool {
    let mut parts: Vec<_> = path.split('/').collect();
    if parts.len() > 4 {
        return false;
    }
    let Some((name, extension)) = parts.pop().and_then(|name| name.rsplit_once('.')) else {
        return false;
    };
    let segment = |value: &str, max| {
        !value.is_empty()
            && value.len() <= max
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            && !matches!(
                value.to_ascii_uppercase().as_str(),
                "CON"
                    | "PRN"
                    | "AUX"
                    | "NUL"
                    | "COM0"
                    | "COM1"
                    | "COM2"
                    | "COM3"
                    | "COM4"
                    | "COM5"
                    | "COM6"
                    | "COM7"
                    | "COM8"
                    | "COM9"
                    | "LPT0"
                    | "LPT1"
                    | "LPT2"
                    | "LPT3"
                    | "LPT4"
                    | "LPT5"
                    | "LPT6"
                    | "LPT7"
                    | "LPT8"
                    | "LPT9"
            )
    };
    segment(name, 96)
        && parts.into_iter().all(|part| segment(part, 64))
        && matches!(
            extension,
            "xml" | "json" | "txt" | "png" | "jpg" | "jpeg" | "webp" | "mp3"
        )
}

fn validate_swf(data: &[u8]) -> AppResult<()> {
    let invalid = || failure("INVALID_SWF", "文件不是完整的 Flash 游戏");
    if data.len() < 8 || data.len() > MAX_SWF {
        return Err(invalid());
    }
    let length = u32::from_le_bytes(data[4..8].try_into().map_err(internal)?) as usize;
    if !(8..=MAX_SWF).contains(&length) {
        return Err(invalid());
    }
    match &data[..3] {
        b"FWS" if data.len() == length => Ok(()),
        b"CWS" => {
            let mut stream = flate2::read::ZlibDecoder::new(&data[8..]).take((length - 7) as u64);
            if std::io::copy(&mut stream, &mut std::io::sink()).map_err(|_| invalid())? as usize
                == length - 8
            {
                Ok(())
            } else {
                Err(invalid())
            }
        }
        _ => Err(failure("INVALID_SWF", "仅支持完整的 FWS 或 CWS 格式")),
    }
}

impl Library {
    pub fn open(root: &Path, downloads: &Path) -> AppResult<Self> {
        let db = Connection::open(root.join("library.sqlite")).map_err(internal)?;
        db.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(internal)?;
        db.execute_batch("PRAGMA journal_mode=DELETE;")
            .map_err(internal)?;
        db.execute_batch(include_str!("library.sql").trim_start_matches('\u{feff}'))
            .map_err(internal)?;
        if !db.prepare("SELECT installed FROM games").is_ok() {
            db.execute(
                "ALTER TABLE games ADD COLUMN installed INTEGER NOT NULL DEFAULT 1",
                [],
            )
            .map_err(internal)?;
        }
        db.execute(
            "ATTACH DATABASE ?1 AS user_favorites",
            [root.join("favorites.sqlite").to_string_lossy().as_ref()],
        )
        .map_err(internal)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS user_favorites.favorites (game_id TEXT PRIMARY KEY);",
        )
        .map_err(internal)?;
        Ok(Self {
            db: Mutex::new(db),
            downloads: downloads.to_owned(),
            session_prefix: format!("{}.", fresh_id()),
        })
    }

    pub fn seed(&self, id: &str, manifest: &[u8], seed_swf: &[u8]) -> AppResult<()> {
        self.install_seed(id, manifest, seed_swf, true)
    }

    pub fn install_seed(
        &self,
        id: &str,
        manifest: &[u8],
        seed_swf: &[u8],
        respect_uninstall: bool,
    ) -> AppResult<()> {
        let seed: Seed = serde_json::from_slice(manifest).map_err(internal)?;
        if !id.starts_with("offical-")
            || !valid_id(id)
            || seed
                .id
                .as_deref()
                .is_some_and(|manifest_id| manifest_id != id)
            || seed_swf.len() != seed.bytes
            || hash(seed_swf) != seed.sha256
            || seed
                .logo
                .iter()
                .chain(&seed.screenshots)
                .any(|name| !valid_image(name))
        {
            return Err(failure("INVALID_SEED", "平台示例包校验失败"));
        }
        let skipped: bool = self
            .db()?
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM games WHERE id=?1 AND installed=0)",
                [id],
                |row| row.get(0),
            )
            .map_err(internal)?;
        if respect_uninstall && skipped {
            return Ok(());
        }
        let installed = self.install(
            id,
            "offical",
            seed.metadata,
            seed_swf,
            seed.logo,
            seed.screenshots,
        )?;
        if installed != id {
            return Err(failure("DUPLICATE_OFFICAL", "平台目录中存在重复游戏资源"));
        }
        Ok(())
    }

    fn db(&self) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
        self.db.lock().map_err(internal)
    }

    fn install(
        &self,
        id: &str,
        namespace: &str,
        metadata: GameMetadata,
        bytes: &[u8],
        logo: Option<String>,
        screenshots: Vec<String>,
    ) -> AppResult<String> {
        self.install_with_media(id, namespace, metadata, bytes, logo, screenshots, &[])
    }

    pub(crate) fn install_with_media(
        &self,
        id: &str,
        namespace: &str,
        metadata: GameMetadata,
        bytes: &[u8],
        logo: Option<String>,
        screenshots: Vec<String>,
        media: &[(String, Vec<u8>)],
    ) -> AppResult<String> {
        validate_metadata(&metadata)?;
        validate_swf(bytes)?;
        let digest = hash(bytes);
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        // 自动编号在同一写事务内分配；卸载记录也占用编号。
        let assigned_id;
        let id = if id.is_empty() {
            let latest: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(CAST(substr(id, 6) AS INTEGER)), 0) FROM games
                 WHERE namespace='user' AND substr(id, 6) NOT GLOB '*[^0-9]*'",
                    [],
                    |row| row.get(0),
                )
                .map_err(internal)?;
            let next = latest
                .checked_add(1)
                .ok_or_else(|| failure("ID_LIMIT", "游戏编号已用尽"))?;
            assigned_id = format!("user-{next:06}");
            assigned_id.as_str()
        } else {
            id
        };
        let existing: Option<String> = tx
            .query_row("SELECT content_sha256 FROM games WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(internal)?;
        if existing.as_ref().is_some_and(|value| value != &digest) {
            return Err(failure("ID_CONFLICT", "编号已对应另一份游戏资源"));
        }
        let duplicate;
        let (id, existing_row) = if existing.is_none() && namespace == "user" {
            if let Some(other) = tx
                .query_row(
                    "SELECT id FROM games WHERE namespace=?1 AND content_sha256=?2",
                    params![namespace, digest],
                    |r| r.get::<_, String>(0),
                )
                .optional()
                .map_err(internal)?
            {
                duplicate = other;
                (duplicate.as_str(), true)
            } else {
                (id, false)
            }
        } else {
            (id, existing.is_some())
        };
        for (name, data) in media {
            self.write_media(id, name, data)?;
        }
        if !self
            .read_media(id, "game.swf")
            .is_some_and(|file| hash(&file) == digest)
        {
            self.write_media(id, "game.swf", bytes)?;
        }
        let controls = serde_json::to_string(&metadata.controls).map_err(internal)?;
        let variant = serde_json::to_string(&metadata.variant).map_err(internal)?;
        let images = serde_json::to_string(&screenshots).map_err(internal)?;
        if existing_row && (namespace == "offical" || !media.is_empty()) {
            tx.execute("UPDATE games SET title=?2, description=?3, genre=?4, controls_json=?5, variant_json=?6, logo=?7, screenshots_json=?8 WHERE id=?1",
                params![id, metadata.title, metadata.description, metadata.genre, controls, variant, logo, images]).map_err(internal)?;
        } else if !existing_row {
            tx.execute("INSERT INTO games (id, namespace, title, description, genre, controls_json, variant_json, logo, screenshots_json, content_sha256, size_bytes) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                params![id, namespace, metadata.title, metadata.description, metadata.genre, controls, variant, logo, images, digest, bytes.len()]).map_err(internal)?;
        }
        tx.execute("UPDATE games SET installed=1 WHERE id=?1", [id])
            .map_err(internal)?;
        tx.commit().map_err(internal)?;
        Ok(id.into())
    }

    pub fn import(&self, header: ImportHeader, bytes: &[u8]) -> AppResult<LibraryGame> {
        validate_swf(bytes)?;
        if let Some(id) = &header.game_id {
            user_id(id)?;
        }
        let id = header.game_id.as_deref().unwrap_or_default();
        let metadata = GameMetadata {
            title: header.title.trim().to_owned(),
            description: String::new(),
            genre: String::new(),
            controls: vec![],
            variant: GameVariant {
                kind: VariantKind::Original,
                label: String::new(),
            },
        };
        let id = self.install(id, "user", metadata, bytes, None, vec![])?;
        self.list()?
            .into_iter()
            .find(|game| game.id == id)
            .ok_or_else(|| failure("GAME_NOT_FOUND", "游戏未入库"))
    }

    pub fn list(&self) -> AppResult<Vec<LibraryGame>> {
        let db = self.db()?;
        let mut statement = db.prepare("SELECT id,namespace,title,description,genre,controls_json,variant_json,logo,screenshots_json,EXISTS(SELECT 1 FROM user_favorites.favorites f WHERE f.game_id=games.id),last_played_at,installed FROM games WHERE installed=1 OR namespace='offical' ORDER BY namespace, CASE WHEN namespace='offical' AND substr(id,9) NOT GLOB '*[^0-9]*' THEN CAST(substr(id,9) AS INTEGER) ELSE 0 END, rowid").map_err(internal)?;
        let mut rows = statement.query([]).map_err(internal)?;
        let mut games = Vec::new();
        while let Some(row) = rows.next().map_err(internal)? {
            let id: String = row.get(0).map_err(internal)?;
            let installed: bool = row.get(11).map_err(internal)?;
            let logo: Option<String> = row.get(7).map_err(internal)?;
            let images: Vec<String> =
                serde_json::from_str(&row.get::<_, String>(8).map_err(internal)?)
                    .map_err(internal)?;
            games.push(LibraryGame {
                installed,
                playable: installed
                    && self
                        .media_path(&id, "game.swf")
                        .is_some_and(|path| path.is_file()),
                logo_url: logo.map(|file| media_url(&format!("games/{id}/{file}"))),
                screenshot_urls: images
                    .iter()
                    .map(|file| media_url(&format!("games/{id}/{file}")))
                    .collect(),
                id,
                namespace: row.get(1).map_err(internal)?,
                favorite: row.get(9).map_err(internal)?,
                last_played_at: row.get(10).map_err(internal)?,
                metadata: GameMetadata {
                    title: row.get(2).map_err(internal)?,
                    description: row.get(3).map_err(internal)?,
                    genre: row.get(4).map_err(internal)?,
                    controls: serde_json::from_str(&row.get::<_, String>(5).map_err(internal)?)
                        .map_err(internal)?,
                    variant: serde_json::from_str(&row.get::<_, String>(6).map_err(internal)?)
                        .map_err(internal)?,
                },
            });
        }
        Ok(games)
    }

    pub fn update_metadata(&self, request: MetadataRequest) -> AppResult<()> {
        user_id(&request.game_id)?;
        validate_metadata(&request.metadata)?;
        let game = request.metadata;
        changed(self.db()?.execute("UPDATE games SET title=?2,description=?3,genre=?4,controls_json=?5,variant_json=?6 WHERE id=?1 AND namespace='user'",
            params![request.game_id, game.title.trim(), game.description, game.genre, serde_json::to_string(&game.controls).map_err(internal)?, serde_json::to_string(&game.variant).map_err(internal)?]).map_err(internal)?)
    }

    pub fn set_logo(&self, id: &str, bytes: &[u8]) -> AppResult<()> {
        user_id(id)?;
        let file = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "logo.png"
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            "logo.jpg"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "logo.webp"
        } else {
            return Err(failure("INVALID_IMAGE", "仅支持 PNG、JPEG 和 WebP"));
        };
        if bytes.len() > 4 * 1024 * 1024 {
            return Err(failure("INVALID_IMAGE", "图标超过 4 MB"));
        }
        let db = self.db()?;
        ensure_game(&db, id)?;
        self.write_media(id, file, bytes)?;
        db.execute("UPDATE games SET logo=?2 WHERE id=?1", params![id, file])
            .map_err(internal)?;
        Ok(())
    }

    pub fn favorite(&self, request: FavoriteRequest) -> AppResult<()> {
        let db = self.db()?;
        let listed: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM games WHERE id=?1 AND (installed=1 OR namespace='offical'))",
            [&request.game_id], |row| row.get(0),
        ).map_err(internal)?;
        if !listed {
            return Err(failure("GAME_NOT_FOUND", "游戏不存在"));
        }
        let sql = if request.favorite {
            "INSERT OR IGNORE INTO user_favorites.favorites VALUES (?1)"
        } else {
            "DELETE FROM user_favorites.favorites WHERE game_id=?1"
        };
        db.execute(sql, [request.game_id]).map_err(internal)?;
        Ok(())
    }

    pub fn slots(&self, id: &str) -> AppResult<Vec<SaveSlot>> {
        let db = self.db()?;
        let mut statement = db
            .prepare("SELECT save_key FROM game_saves WHERE game_id=?1 ORDER BY save_key")
            .map_err(internal)?;
        let slots = statement
            .query_map([id], |row| row.get::<_, String>(0))
            .map_err(internal)?;
        slots
            .enumerate()
            .map(|(index, key)| {
                let key = key.map_err(internal)?;
                Ok(SaveSlot {
                    key,
                    label: format!("存档 {}", index + 1),
                })
            })
            .collect()
    }

    pub fn delete_save(&self, request: DeleteSaveRequest) -> AppResult<()> {
        let mut db = self.db()?;
        let tx = db.transaction().map_err(internal)?;
        tx.execute(
            "UPDATE games SET play_token=NULL WHERE id=?1",
            [&request.game_id],
        )
        .map_err(internal)?;
        changed(
            tx.execute(
                "DELETE FROM game_saves WHERE game_id=?1 AND save_key=?2",
                params![request.game_id, request.key],
            )
            .map_err(internal)?,
        )?;
        tx.commit().map_err(internal)
    }

    pub fn uninstall(&self, request: UninstallRequest) -> AppResult<()> {
        let id = &request.game_id;
        let mut db = self.db()?;
        let tx = db.transaction().map_err(internal)?;
        ensure_game(&tx, id)?;
        let folder = self
            .media_path(id, "game.swf")
            .ok_or_else(|| failure("INVALID_PATH", "游戏目录无效"))?;
        let folder = folder.parent().unwrap();
        let moved = if folder.exists() {
            let canonical = folder.canonicalize().map_err(internal)?;
            if !canonical.starts_with(self.downloads.canonicalize().map_err(internal)?)
                || fs::symlink_metadata(folder)
                    .map_err(internal)?
                    .file_type()
                    .is_symlink()
            {
                return Err(failure("INVALID_PATH", "游戏目录越界"));
            }
            let tombstone = folder.with_file_name(format!(".removed-{}", fresh_id()));
            fs::rename(folder, &tombstone).map_err(internal)?;
            Some(tombstone)
        } else {
            None
        };
        let result = (|| {
            tx.execute("UPDATE games SET installed=0, play_token=NULL, logo=CASE WHEN namespace='user' THEN NULL ELSE logo END, screenshots_json=CASE WHEN namespace='user' THEN '[]' ELSE screenshots_json END WHERE id=?1", [id]).map_err(internal)?;
            tx.execute(
                "DELETE FROM user_favorites.favorites WHERE game_id=?1",
                [id],
            )
            .map_err(internal)?;
            if request.delete_saves {
                tx.execute("DELETE FROM game_saves WHERE game_id=?1", [id])
                    .map_err(internal)?;
            }
            tx.commit().map_err(internal)
        })();
        if let Some(tombstone) = moved {
            if result.is_ok() {
                if let Err(error) = fs::remove_dir_all(tombstone) {
                    eprintln!("FlashBox: {error}");
                }
            } else {
                fs::rename(tombstone, folder).map_err(internal)?;
            }
        }
        result
    }

    pub(crate) fn write_media(&self, id: &str, name: &str, bytes: &[u8]) -> AppResult<()> {
        let dest = self
            .media_path(id, name)
            .ok_or_else(|| failure("INVALID_PATH", "资源路径无效"))?;
        let directory = dest.parent().expect("game directory");
        fs::create_dir_all(directory).map_err(internal)?;
        if !directory
            .canonicalize()
            .map_err(internal)?
            .starts_with(self.downloads.canonicalize().map_err(internal)?)
        {
            return Err(failure("INVALID_PATH", "资源目录越界"));
        }
        let temp = directory.join(format!(".{}.tmp", fresh_id()));
        if let Err(error) = fs::write(&temp, bytes).and_then(|_| fs::rename(&temp, dest)) {
            let _ = fs::remove_file(&temp);
            return Err(internal(error));
        }
        Ok(())
    }

    fn media_path(&self, id: &str, name: &str) -> Option<PathBuf> {
        if !valid_id(id)
            || (name != "game.swf"
                && !valid_image(name)
                && !name.strip_prefix("resources/").is_some_and(valid_resource))
        {
            return None;
        }
        let namespace = if id.starts_with("offical-") {
            "offical"
        } else {
            "uesr"
        };
        Some(self.downloads.join(namespace).join(id).join(name))
    }

    pub fn read_media(&self, id: &str, name: &str) -> Option<Vec<u8>> {
        let path = self.media_path(id, name)?.canonicalize().ok()?;
        if !path.starts_with(self.downloads.canonicalize().ok()?) || !path.is_file() {
            return None;
        }
        if path.metadata().ok()?.len() > MAX_SWF as u64 {
            return None;
        }
        fs::read(path).ok()
    }

    pub fn start(&self, id: &str) -> AppResult<PlaybackSession> {
        let bytes = self
            .read_media(id, "game.swf")
            .ok_or_else(|| failure("MISSING_GAME", "游戏文件不存在"))?;
        let token = format!("{}{}", self.session_prefix, fresh_id());
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        let expected: String = tx
            .query_row(
                "SELECT content_sha256 FROM games WHERE id=?1 AND installed=1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(internal)?
            .ok_or_else(|| failure("GAME_NOT_FOUND", "游戏未入库"))?;
        if hash(&bytes) != expected {
            return Err(failure(
                "GAME_CHANGED",
                "游戏文件与入库版本不符，已停止启动以保护存档",
            ));
        }
        changed(
            tx.execute(
                "UPDATE games SET play_token=?2 WHERE id=?1",
                params![id, token],
            )
            .map_err(internal)?,
        )?;
        let saves = read_saves(&tx, id)?;
        tx.commit().map_err(internal)?;
        Ok(PlaybackSession {
            session_id: token,
            frame_url: media_url("runtime/player.html"),
            game_url: media_url(&format!("games/{id}/game.swf")),
            // 7k7k 中文版使用相对路径读取独立关卡数据。
            resource_base: if self
                .media_path(id, "game.swf")
                .and_then(|path| path.parent().map(|folder| folder.join("resources")))
                .is_some_and(|folder| folder.is_dir())
            {
                Some(media_url(&format!("games/{id}/resources/")))
            } else {
                (expected == "f273c223ad4d13426c81741bf72afaa4ad8c0b86d805afbec626826f4bf78ebf")
                    .then(|| media_url("compat/final-ninja/"))
            },
            saves,
        })
    }

    pub fn mark_played(&self, request: SessionRequest) -> AppResult<()> {
        self.validate_session(&request.session_id)?;
        changed(
            self.db()?
                .execute(
                    "UPDATE games SET last_played_at=?3 WHERE id=?1 AND play_token=?2",
                    params![request.game_id, request.session_id, now()],
                )
                .map_err(internal)?,
        )
    }

    pub fn stop(&self, request: SessionRequest) -> AppResult<()> {
        self.validate_session(&request.session_id)?;
        self.db()?
            .execute(
                "UPDATE games SET play_token=NULL WHERE id=?1 AND play_token=?2",
                params![request.game_id, request.session_id],
            )
            .map_err(internal)?;
        Ok(())
    }

    pub fn write_save(&self, request: SaveWriteRequest) -> AppResult<()> {
        self.validate_session(&request.session_id)?;
        if request.key.is_empty()
            || request.key.len() > 1024
            || request.key.contains('\0')
            || request.data.as_ref().is_some_and(|data| {
                data.len() > MAX_SLOT
                    || data.is_empty()
                    || data.len() % 4 != 0
                    || !data.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')
                    })
            })
        {
            return Err(failure("INVALID_SAVE", "存档数据不符合约束"));
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(internal)?;
        let current: Option<String> = tx
            .query_row(
                "SELECT play_token FROM games WHERE id=?1",
                [&request.game_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(internal)?
            .flatten();
        if current.as_deref() != Some(&request.session_id) {
            return Err(failure("STALE_PLAYBACK", "游戏会话已结束"));
        }
        if let Some(data) = request.data {
            let other_size: usize = tx.query_row("SELECT COALESCE(SUM(length(data)), 0) FROM game_saves WHERE game_id=?1 AND save_key!=?2",
                params![request.game_id, request.key], |row| row.get(0)).map_err(internal)?;
            if other_size + data.len() > MAX_SAVE {
                return Err(failure("SAVE_LIMIT", "此游戏的存档空间已满"));
            }
            tx.execute("INSERT INTO game_saves VALUES (?1,?2,?3) ON CONFLICT(game_id,save_key) DO UPDATE SET data=excluded.data",
                params![request.game_id, request.key, data]).map_err(internal)?;
        } else {
            tx.execute(
                "DELETE FROM game_saves WHERE game_id=?1 AND save_key=?2",
                params![request.game_id, request.key],
            )
            .map_err(internal)?;
        }
        tx.commit().map_err(internal)
    }

    fn validate_session(&self, token: &str) -> AppResult<()> {
        if token.starts_with(&self.session_prefix) {
            Ok(())
        } else {
            Err(failure("STALE_PLAYBACK", "游戏会话已结束"))
        }
    }
}

pub fn media_url(path: &str) -> String {
    if cfg!(any(target_os = "windows", target_os = "android")) {
        format!("http://flashbox-media.localhost/{path}")
    } else {
        format!("flashbox-media://localhost/{path}")
    }
}
fn validate_metadata(metadata: &GameMetadata) -> AppResult<()> {
    if metadata.title.trim().is_empty()
        || metadata.title.chars().count() > 120
        || metadata.description.chars().count() > 4000
        || metadata.genre.chars().count() > 60
        || metadata.variant.label.chars().count() > 120
        || metadata.controls.len() > 24
        || metadata.controls.iter().any(|row| {
            row.input.trim().is_empty()
                || row.action.trim().is_empty()
                || row.input.chars().count() > 60
                || row.action.chars().count() > 160
        })
    {
        return Err(failure(
            "INVALID_METADATA",
            "游戏名称、分类、键位或简介超出范围",
        ));
    }
    Ok(())
}
fn changed(rows: usize) -> AppResult<()> {
    if rows == 0 {
        Err(failure("GAME_NOT_FOUND", "游戏或会话不存在"))
    } else {
        Ok(())
    }
}
fn ensure_game(db: &Connection, id: &str) -> AppResult<()> {
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM games WHERE id=?1 AND installed=1)",
            [id],
            |r| r.get(0),
        )
        .map_err(internal)?;
    changed(usize::from(exists))
}
fn read_saves(db: &Connection, id: &str) -> AppResult<Saves> {
    let mut query = db
        .prepare("SELECT save_key,data FROM game_saves WHERE game_id=?1")
        .map_err(internal)?;
    let entries = query
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(internal)?;
    entries.collect::<Result<_, _>>().map_err(internal)
}

