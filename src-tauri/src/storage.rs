// 开发数据、目录迁移及恢复操作；仅操作 FlashBox 创建的子目录。
use crate::{
    contracts::*,
    library::{failure, Library},
};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};
use uuid::Uuid;

const OWNER: &str = ".flashbox-owned";
pub struct Store {
    root: PathBuf,
    _lock: fs::File,
    defaults: Locations,
    inner: Mutex<Active>,
}
struct Active {
    record: LocationRecord,
    library: Option<Library>,
}
struct Transfer {
    source: PathBuf,
    target: PathBuf,
    staged: PathBuf,
    retired: PathBuf,
}

#[derive(Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LocationRecord {
    #[serde(flatten)]
    paths: Locations,
    #[serde(default)]
    transaction: Option<Uuid>,
    #[serde(default)]
    factory_reset: bool,
}
#[derive(Clone, serde::Deserialize, serde::Serialize)]
struct Journal {
    id: Uuid,
    before: Locations,
    after: Locations,
    reset_settings: bool,
    empty: bool,
}
fn map_location_paths(paths: &mut Locations, map: impl Fn(&Path) -> PathBuf) {
    paths.data_parent = map(&paths.data_parent);
    paths.download_parent = map(&paths.download_parent);
}

impl Journal {
    fn plan(&self) -> Vec<Transfer> {
        owned_directories(&self.before)
            .into_iter()
            .zip(owned_directories(&self.after))
            .enumerate()
            .filter(|(index, (source, target))| {
                self.empty || source != target || (*index == 0 && self.reset_settings)
            })
            .map(|(_, (source, target))| {
                let id = self.id.simple();
                let suffix = target.file_name().unwrap().to_string_lossy();
                Transfer {
                    staged: target.with_file_name(format!(".flashbox-stage-{id}-{suffix}")),
                    retired: source.with_file_name(format!(".flashbox-old-{id}-{suffix}")),
                    source,
                    target,
                }
            })
            .collect()
    }

    fn recover(&self, root: &Path, committed: bool) -> AppResult<()> {
        for transfer in self.plan().into_iter().rev() {
            if committed {
                if transfer.retired.exists() {
                    validate_owned(&transfer.retired)?;
                    fs::remove_dir_all(&transfer.retired).map_err(storage_error)?;
                }
            } else if transfer.retired.exists() {
                validate_owned(&transfer.retired)?;
                if transfer.target.exists() && !transfer.staged.exists() {
                    validate_owned(&transfer.target)?;
                    fs::rename(&transfer.target, &transfer.staged).map_err(storage_error)?;
                }
                fs::rename(&transfer.retired, &transfer.source).map_err(storage_error)?;
            }
            if transfer.staged.exists() {
                validate_owned(&transfer.staged)?;
                fs::remove_dir_all(&transfer.staged).map_err(storage_error)?;
            }
        }
        fs::remove_file(root.join("location-move.json")).map_err(storage_error)
    }
}

fn storage_error(error: impl std::fmt::Display) -> AppError {
    eprintln!("FlashBox storage: {error}");
    failure(
        "STORAGE_ERROR",
        "目录或文件操作失败，请检查访问权限和剩余空间。",
    )
}
fn bad_path() -> AppError {
    failure(
        "INVALID_PATH",
        "请选择已有的父目录，并确保目标子目录没有被其他文件占用。",
    )
}
fn owned_directories(paths: &Locations) -> [PathBuf; 3] {
    [
        paths.data_parent.join("user-data"),
        paths.download_parent.join("offical"),
        paths.download_parent.join("uesr"),
    ]
}
pub(crate) fn atomic_json<T: serde::Serialize>(path: &Path, value: &T) -> AppResult<()> {
    let data = serde_json::to_vec_pretty(value).map_err(storage_error)?;
    let temp = path.with_file_name(format!(".settings-{}.tmp", Uuid::new_v4().simple()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        file.write_all(&data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(storage_error(error));
    }
    Ok(())
}
fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> AppResult<Option<T>> {
    match fs::read(path) {
        Ok(data) => serde_json::from_slice(&data)
            .map(Some)
            .map_err(storage_error),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(storage_error(error)),
    }
}
fn validate_owned(path: &Path) -> AppResult<()> {
    let direct = path
        .parent()
        .ok_or_else(bad_path)?
        .canonicalize()
        .map_err(storage_error)?
        .join(path.file_name().ok_or_else(bad_path)?);
    if path.canonicalize().map_err(storage_error)? != direct
        || fs::read(path.join(OWNER)).map_err(storage_error)? != b"FlashBox\n"
    {
        return Err(bad_path());
    }
    Ok(())
}
fn create_owned(path: &Path) -> AppResult<()> {
    if path.exists() {
        return validate_owned(path);
    }
    fs::create_dir(path).map_err(storage_error)?;
    fs::write(path.join(OWNER), b"FlashBox\n").map_err(storage_error)
}
fn copy_owned(source: &Path, target: &Path) -> AppResult<()> {
    for item in fs::read_dir(source).map_err(storage_error)? {
        let item = item.map_err(storage_error)?;
        let target = target.join(item.file_name());
        let stored = item.path();
        let kind = item.file_type().map_err(storage_error)?;
        let expected = source
            .canonicalize()
            .map_err(storage_error)?
            .join(item.file_name());
        if stored.canonicalize().map_err(storage_error)? != expected {
            return Err(bad_path());
        }
        if kind.is_dir() {
            fs::create_dir(&target).map_err(storage_error)?;
            copy_owned(&stored, &target)?;
        } else if kind.is_file() {
            fs::copy(&stored, &target).map_err(storage_error)?;
            fs::OpenOptions::new()
                .write(true)
                .open(&target)
                .and_then(|f| f.sync_all())
                .map_err(storage_error)?;
        } else {
            return Err(bad_path());
        }
    }
    Ok(())
}
impl Store {
    pub fn open(root: PathBuf) -> AppResult<Self> {
        fs::create_dir_all(root.join("data")).map_err(storage_error)?;
        fs::create_dir_all(root.join("downloads")).map_err(storage_error)?;
        let root = root.canonicalize().map_err(storage_error)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("storage.lock"))
            .map_err(storage_error)?;
        #[cfg(not(target_os = "android"))]
        let lock_result = lock.try_lock().map_err(|error| match error {
            fs::TryLockError::WouldBlock => io::ErrorKind::WouldBlock.into(),
            fs::TryLockError::Error(error) => error,
        });
        #[cfg(target_os = "android")]
        let lock_result = {
            use std::os::fd::AsRawFd;

            // Rust 1.90 的 File::try_lock 未在 Android 上实现。
            // SAFETY: lock 在调用期间持有有效的文件描述符。
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                Ok(())
            } else {
                Err(io::Error::last_os_error())
            }
        };
        lock_result.map_err(|error| {
            if error.kind() == io::ErrorKind::WouldBlock {
                failure("DATA_IN_USE", "此数据目录已被另一个 FlashBox 实例使用。")
            } else {
                storage_error(error)
            }
        })?;
        let defaults = Locations {
            data_parent: root.join("data"),
            download_parent: root.join("downloads"),
        };
        let mut record: LocationRecord =
            read_json(&root.join("locations.json"))?.unwrap_or_else(|| LocationRecord {
                paths: defaults.clone(),
                transaction: None,
                factory_reset: false,
            });
        map_location_paths(&mut record.paths, |path| root.join(path));
        if let Some(mut journal) = read_json::<Journal>(&root.join("location-move.json"))? {
            map_location_paths(&mut journal.before, |path| root.join(path));
            map_location_paths(&mut journal.after, |path| root.join(path));
            let committed = record.transaction == Some(journal.id);
            if (!committed && journal.before != record.paths)
                || (committed && journal.after != record.paths)
            {
                return Err(bad_path());
            }
            journal.recover(&root, committed)?;
        }
        let paths = &record.paths;
        for dir in owned_directories(&paths) {
            create_owned(&dir)?;
        }
        let library = Library::open(&paths.data_parent.join("user-data"), &paths.download_parent)?;
        let store = Self {
            root,
            _lock: lock,
            defaults,
            inner: Mutex::new(Active {
                record,
                library: Some(library),
            }),
        };
        {
            let active = store.active()?;
            let settings = active
                .record
                .paths
                .data_parent
                .join("user-data/settings.json");
            if !settings.exists() {
                atomic_json(&settings, &Settings::default())?;
            }
        }
        Ok(store)
    }
    fn active(&self) -> AppResult<MutexGuard<'_, Active>> {
        self.inner.lock().map_err(storage_error)
    }
    pub fn with<T>(&self, action: impl FnOnce(&Library) -> AppResult<T>) -> AppResult<T> {
        let active = self.active()?;
        action(
            active
                .library
                .as_ref()
                .ok_or_else(|| failure("NOT_AVAILABLE", "游戏库暂不可用"))?,
        )
    }
    pub fn locations(&self) -> AppResult<Locations> {
        Ok(self.active()?.record.paths.clone())
    }
    pub fn settings(&self) -> AppResult<Settings> {
        let active = self.active()?;
        Ok(read_json(
            &active
                .record
                .paths
                .data_parent
                .join("user-data/settings.json"),
        )?
        .unwrap_or_default())
    }
    pub fn set_settings(&self, settings: Settings) -> AppResult<Settings> {
        let active = self.active()?;
        atomic_json(
            &active
                .record
                .paths
                .data_parent
                .join("user-data/settings.json"),
            &settings,
        )?;
        Ok(settings)
    }
    pub fn should_seed(&self) -> AppResult<bool> {
        Ok(!self.active()?.record.factory_reset)
    }
    pub fn factory_reset(&self) -> AppResult<()> {
        self.change(self.defaults.clone(), true, true).map(|_| ())
    }
    pub fn reset_settings(&self) -> AppResult<Locations> {
        self.change(self.defaults.clone(), true, false)
    }
    pub fn move_locations(&self, paths: Locations) -> AppResult<Locations> {
        self.change(paths, false, false)
    }

    fn change(&self, paths: Locations, reset_settings: bool, empty: bool) -> AppResult<Locations> {
        let mut active = self.active()?;
        let paths = Locations {
            data_parent: paths.data_parent.canonicalize().map_err(storage_error)?,
            download_parent: paths
                .download_parent
                .canonicalize()
                .map_err(storage_error)?,
        };
        if !paths.data_parent.is_dir() || !paths.download_parent.is_dir() {
            return Err(bad_path());
        }
        let original = active.record.paths.clone();
        let old = owned_directories(&original);
        let new = owned_directories(&paths);
        for (index, target) in new.iter().enumerate() {
            if old
                .iter()
                .chain(new.iter())
                .any(|dir| dir != target && (target.starts_with(dir) || dir.starts_with(target)))
                || (target != &old[index]
                    && (old.contains(target) || target.symlink_metadata().is_ok()))
            {
                return Err(bad_path());
            }
        }
        for source in &old {
            validate_owned(source)?;
        }
        if self.root.join("location-move.json").exists() {
            return Err(failure(
                "STORAGE_ERROR",
                "上一次目录操作仍待恢复，请重新启动后重试。",
            ));
        }
        let journal = Journal {
            id: Uuid::new_v4(),
            before: original.clone(),
            after: paths.clone(),
            reset_settings,
            empty,
        };
        let transfers = journal.plan();
        if transfers.is_empty() {
            return Ok(original);
        }
        let record = LocationRecord {
            paths: paths.clone(),
            transaction: Some(journal.id),
            factory_reset: active.record.factory_reset || empty,
        };
        // 工具目录整体搬动后，内部路径跟随迁移，外部目录仍用绝对路径。
        let relative = |path: &Path| path.strip_prefix(&self.root).unwrap_or(path).to_path_buf();
        let mut stored_journal = journal.clone();
        map_location_paths(&mut stored_journal.before, relative);
        map_location_paths(&mut stored_journal.after, relative);
        let mut stored_record = record.clone();
        map_location_paths(&mut stored_record.paths, relative);
        atomic_json(&self.root.join("location-move.json"), &stored_journal)?;
        // 关闭数据库后再复制完整文件；旧目录直到提交前仍能原位恢复。
        drop(active.library.take());
        let operation = (|| -> AppResult<Library> {
            for transfer in &transfers {
                create_owned(&transfer.staged)?;
                if !empty {
                    copy_owned(&transfer.source, &transfer.staged)?;
                }
                if transfer.target == new[0] && reset_settings {
                    atomic_json(&transfer.staged.join("settings.json"), &Settings::default())?;
                }
            }
            for transfer in &transfers {
                fs::rename(&transfer.source, &transfer.retired).map_err(storage_error)?;
                fs::rename(&transfer.staged, &transfer.target).map_err(storage_error)?;
            }
            let replacement = Library::open(&new[0], &paths.download_parent)?;
            atomic_json(&self.root.join("locations.json"), &stored_record)?;
            Ok(replacement)
        })();
        match operation {
            Ok(replacement) => {
                active.library = Some(replacement);
                active.record = record;
                if let Err(error) = journal.recover(&self.root, true) {
                    eprintln!("FlashBox storage cleanup: {}", error.message);
                }
                Ok(paths)
            }
            Err(error) => {
                let recovered = journal.recover(&self.root, false);
                active.library = Library::open(&old[0], &original.download_parent).ok();
                if recovered.is_err() || active.library.is_none() {
                    Err(failure(
                        "ROLLBACK_ERROR",
                        "移动失败，原数据已保留，请重新启动以恢复原目录。",
                    ))
                } else {
                    Err(error)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::ImportHeader;

    struct Fixture {
        root: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../.work/storage-tests")
                .join(Uuid::new_v4().simple().to_string());
            fs::create_dir_all(&root).unwrap();
            Self { root }
        }
        fn store(&self) -> Store {
            Store::open(self.root.clone()).unwrap()
        }
        fn destination(&self) -> Locations {
            let parent = self.root.join("relocated");
            fs::create_dir_all(&parent).unwrap();
            let parent = parent.canonicalize().unwrap();
            Locations {
                data_parent: parent.clone(),
                download_parent: parent,
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    fn populate(store: &Store) {
        store
            .with(|library| {
                let id = "user-demo".to_owned();
                library.import(
                    ImportHeader {
                        game_id: Some(id.clone()),
                        title: "测试游戏".into(),
                    },
                    b"FWS\x08\x08\0\0\0",
                )?;
                library.favorite(FavoriteRequest {
                    game_id: id.clone(),
                    favorite: true,
                })?;
                let playback = library.start(&id)?;
                library.write_save(SaveWriteRequest {
                    game_id: id,
                    session_id: playback.session_id,
                    key: "slot_1".into(),
                    data: Some("YQ==".into()),
                })
            })
            .unwrap();
        store
            .set_settings(Settings {
                theme: Theme::Dark,
                pause_in_background: false,
                ..Settings::default()
            })
            .unwrap();
    }
    fn assert_data(store: &Store) {
        assert!(!store.settings().unwrap().pause_in_background);
        store
            .with(|library| {
                let game = &library.list()?[0];
                assert!(game.favorite && game.playable);
                assert_eq!(library.slots(&game.id)?.len(), 1);
                Ok(())
            })
            .unwrap();
    }
    #[test]
    fn portable_locations_follow_the_application_directory() {
        let fixture = Fixture::new();
        let original = fixture.root.join("original");
        let relocated = fixture.root.join("relocated");
        let store = Store::open(original.clone()).unwrap();
        populate(&store);

        let extra = original.join("extra");
        fs::create_dir(&extra).unwrap();
        let paths = Locations {
            data_parent: extra.canonicalize().unwrap(),
            download_parent: store.locations().unwrap().download_parent,
        };
        store.move_locations(paths).unwrap();
        drop(store);

        fs::rename(original, &relocated).unwrap();
        let store = Store::open(relocated.clone()).unwrap();
        assert_eq!(
            store.locations().unwrap().data_parent,
            relocated.join("extra").canonicalize().unwrap()
        );
        assert_data(&store);
    }

    #[test]
    fn archived_platform_game_can_be_reinstalled_without_losing_save() {
        use crate::contracts::{SaveWriteRequest, UninstallRequest};
        use sha2::{Digest, Sha256};

        let fixture = Fixture::new();
        let store = Store::open(fixture.root.clone()).unwrap();
        let game_id = "offical-test";
        let swf = b"FWS\x08\x08\0\0\0";
        let manifest = serde_json::to_vec(&serde_json::json!({
            "id": game_id, "title": "内置测试游戏", "description": "", "genre": "",
            "controls": [], "variant": {"kind": "original", "label": ""},
            "logo": null, "screenshots": [], "bytes": swf.len(),
            "sha256": format!("{:x}", Sha256::digest(swf)),
        }))
        .unwrap();
        store
            .with(|library| {
                library.seed(game_id, &manifest, swf)?;
                let playback = library.start(game_id)?;
                library.write_save(SaveWriteRequest {
                    game_id: game_id.into(),
                    session_id: playback.session_id,
                    key: "slot_1".into(),
                    data: Some("YQ==".into()),
                })?;
                library.uninstall(UninstallRequest {
                    game_id: game_id.into(),
                    delete_saves: false,
                })?;
                library.seed(game_id, &manifest, swf)?;
                assert!(!library.list()?[0].playable);
                library.install_seed(game_id, &manifest, swf, false)?;
                assert!(library.list()?[0].playable);
                assert_eq!(library.slots(game_id)?.len(), 1);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn committed_move_survives_reopen_and_reset() {
        let fixture = Fixture::new();
        let store = fixture.store();
        let old = store.locations().unwrap();
        let next = fixture.destination();
        populate(&store);
        assert_eq!(store.move_locations(next.clone()).unwrap(), next);
        assert!(owned_directories(&old).iter().all(|path| !path.exists()));
        assert!(next
            .data_parent
            .join("user-data/favorites.sqlite")
            .is_file());
        drop(store);
        let store = fixture.store();
        assert_eq!(store.locations().unwrap(), next);
        assert_data(&store);
        assert_eq!(store.reset_settings().unwrap(), old);
        assert!(store.settings().unwrap().pause_in_background);
        assert!(store.with(|library| library.list()).unwrap()[0].favorite);
        store.factory_reset().unwrap();
        assert!(store.with(|library| library.list()).unwrap().is_empty());
        drop(store);
        let store = fixture.store();
        assert!(!store.should_seed().unwrap());
        assert!(store
            .with(|library| library.slots("user-demo"))
            .unwrap()
            .is_empty());
    }
    #[test]
    fn commit_failure_restores_original_folders_and_data() {
        let fixture = Fixture::new();
        let store = fixture.store();
        populate(&store);
        let old = store.locations().unwrap();
        let next = fixture.destination();
        fs::create_dir(store.root.join("locations.json")).unwrap();
        assert!(store.move_locations(next.clone()).is_err());
        assert_eq!(store.locations().unwrap(), old);
        assert_data(&store);
        assert!(owned_directories(&next).iter().all(|path| !path.exists()));
        assert!(!store.root.join("location-move.json").exists());
    }
    #[test]
    fn startup_rolls_back_interrupted_move() {
        let fixture = Fixture::new();
        let store = fixture.store();
        populate(&store);
        let root = store.root.clone();
        let original = store.locations().unwrap();
        drop(store);
        let journal = Journal {
            id: Uuid::new_v4(),
            before: original.clone(),
            after: fixture.destination(),
            reset_settings: false,
            empty: false,
        };
        atomic_json(&root.join("location-move.json"), &journal).unwrap();
        let first = &journal.plan()[0];
        create_owned(&first.staged).unwrap();
        copy_owned(&first.source, &first.staged).unwrap();
        fs::rename(&first.source, &first.retired).unwrap();
        fs::rename(&first.staged, &first.target).unwrap();
        let store = fixture.store();
        assert_eq!(store.locations().unwrap(), original);
        assert_data(&store);
        assert!(!first.target.exists());
    }
    #[test]
    fn uninstall_can_keep_saves_then_reimport_and_delete_one_slot() {
        let fixture = Fixture::new();
        let store = fixture.store();
        populate(&store);
        store
            .with(|library| {
                let id = "user-demo".to_owned();
                library.uninstall(UninstallRequest {
                    game_id: id.clone(),
                    delete_saves: false,
                })?;
                assert!(library.list()?.is_empty());
                let game = library.import(
                    ImportHeader {
                        game_id: None,
                        title: "再次导入".into(),
                    },
                    b"FWS\x08\x08\0\0\0",
                )?;
                assert_eq!(game.id, id);
                assert!(!game.favorite);
                let playback = library.start(&id)?;
                library.write_save(SaveWriteRequest {
                    game_id: id.clone(),
                    session_id: playback.session_id,
                    key: "slot_2".into(),
                    data: Some("Yg==".into()),
                })?;
                library.delete_save(DeleteSaveRequest {
                    game_id: id.clone(),
                    key: "slot_1".into(),
                })?;
                assert_eq!(library.slots(&id)?[0].key, "slot_2");
                library.uninstall(UninstallRequest {
                    game_id: id.clone(),
                    delete_saves: true,
                })?;
                assert!(library.slots(&id)?.is_empty());
                Ok(())
            })
            .unwrap();
    }
}

