// ZIP 导入只读取经过校验的清单和资源，不将归档路径解压到磁盘。
use crate::{
    contracts::{AppResult, GameMetadata, LibraryGame},
    drop_import::has_swf_tags,
    library::{
        failure, valid_image, valid_resource, ImportHeader, MAX_RESOURCE, MAX_RESOURCES, MAX_SWF,
    },
    storage::Store,
};
use serde::Deserialize;
use std::io::{Cursor, Read};
use zip::ZipArchive;

#[derive(Deserialize)]
struct Manifest {
    id: Option<serde_json::Value>,
    title: Option<String>,
    #[serde(default, alias = "intro", alias = "summary")]
    description: String,
    #[serde(default)]
    genre: String,
    #[serde(default)]
    controls: Vec<crate::contracts::GameControl>,
    variant: Option<crate::contracts::GameVariant>,
    logo: Option<String>,
    #[serde(default)]
    screenshots: Vec<String>,
    #[serde(default)]
    resources: Vec<String>,
}

fn invalid() -> crate::contracts::AppError {
    failure("INVALID_PACKAGE", "ZIP 游戏包的清单或资源无效")
}

fn read(zip: &mut ZipArchive<Cursor<&[u8]>>, name: &str, limit: usize) -> AppResult<Vec<u8>> {
    let file = zip.by_name(name).map_err(|_| invalid())?;
    if !file.is_file() || file.size() > limit as u64 {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() > limit {
        return Err(invalid());
    }
    Ok(bytes)
}

pub fn import(store: &Store, header: ImportHeader, data: &[u8]) -> AppResult<LibraryGame> {
    if !data.starts_with(b"PK") {
        if !has_swf_tags(data) {
            return Err(failure("INVALID_SWF", "请选择有效的 SWF 或 ZIP 文件"));
        }
        return store.with(|library| library.import(header, data));
    }
    import_zip(store, header.title, data, None)
}

pub fn install_official(store: &Store, id: &str, title: String, data: &[u8]) -> AppResult<()> {
    import_zip(store, title, data, Some(id)).map(|_| ())
}

fn import_zip(
    store: &Store,
    title: String,
    data: &[u8],
    official: Option<&str>,
) -> AppResult<LibraryGame> {
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|_| invalid())?;
    if zip.len() > 128 {
        return Err(invalid());
    }
    let mut manifests = zip.file_names().filter_map(Result::ok).filter(|name| {
        *name == "game.json"
            || name.split_once('/').is_some_and(|(folder, rest)| {
                rest == "game.json" && !matches!(folder, "" | "." | "..") && !folder.contains('\\')
            })
    });
    let manifest_path = manifests.next().ok_or_else(invalid)?.into_owned();
    if manifests.next().is_some() {
        return Err(invalid());
    }
    drop(manifests);
    let prefix = manifest_path.strip_suffix("game.json").unwrap();
    let mut manifest: Manifest =
        serde_json::from_slice(&read(&mut zip, &manifest_path, 128 * 1024)?)
            .map_err(|_| invalid())?;
    if official.is_some() && manifest.id.as_ref().and_then(serde_json::Value::as_str) != official {
        return Err(invalid());
    }
    if manifest.logo.is_none() {
        manifest.logo = ["logo.png", "logo.jpg", "logo.webp"]
            .into_iter()
            .find(|name| zip.index_for_name(&format!("{prefix}{name}")).is_some())
            .map(str::to_owned);
    }
    if manifest.screenshots.is_empty() {
        let mut screenshots: Vec<_> = zip
            .file_names()
            .filter_map(Result::ok)
            .filter_map(|path| path.strip_prefix(prefix).map(str::to_owned))
            .filter(|name| name.starts_with("screenshot-") && valid_image(name))
            .collect();
        screenshots.sort_by_key(|name| name[11..name.len() - 4].parse::<u16>().unwrap_or_default());
        screenshots.truncate(8);
        manifest.screenshots = screenshots;
    }
    let metadata = GameMetadata {
        title: manifest
            .title
            .filter(|title| !title.trim().is_empty())
            .unwrap_or(title),
        description: manifest.description,
        genre: manifest.genre,
        controls: manifest.controls,
        variant: manifest.variant.unwrap_or(crate::contracts::GameVariant {
            kind: crate::contracts::VariantKind::Original,
            label: String::new(),
        }),
    };
    let swf = read(&mut zip, &format!("{prefix}game.swf"), MAX_SWF)?;
    if !has_swf_tags(&swf) || manifest.screenshots.len() > 8 {
        return Err(invalid());
    }
    let mut assets = Vec::new();
    for name in manifest.logo.iter().chain(&manifest.screenshots) {
        if !valid_image(name) {
            return Err(invalid());
        }
        let data = read(&mut zip, &format!("{prefix}{name}"), 4 * 1024 * 1024)?;
        let matches_format = match name.rsplit_once('.').map(|(_, suffix)| suffix) {
            Some("png") => data.starts_with(b"\x89PNG\r\n\x1a\n"),
            Some("jpg") => data.starts_with(b"\xff\xd8\xff"),
            Some("webp") => data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP"),
            _ => false,
        };
        if !matches_format {
            return Err(invalid());
        }
        assets.push((name.clone(), data));
    }
    if manifest.resources.len() > MAX_RESOURCES {
        return Err(invalid());
    }
    let mut paths = std::collections::HashSet::new();
    for path in manifest.resources {
        if !valid_resource(&path) || !paths.insert(path.to_ascii_lowercase()) {
            return Err(invalid());
        }
        let name = format!("resources/{path}");
        let data = read(&mut zip, &format!("{prefix}{name}"), MAX_RESOURCE)?;
        if data.is_empty() {
            return Err(invalid());
        }
        assets.push((name, data));
    }
    store.with(|library| {
        let id = library.install_with_media(
            official.unwrap_or_default(),
            if official.is_some() {
                "offical"
            } else {
                "user"
            },
            metadata,
            &swf,
            manifest.logo,
            manifest.screenshots,
            &assets,
        )?;
        library
            .list()?
            .into_iter()
            .find(|game| game.id == id)
            .ok_or_else(|| failure("GAME_NOT_FOUND", "游戏未入库"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_official_package_and_its_resources_under_the_catalog_id() {
        let fixture =
            std::env::temp_dir().join(format!("flashbox-official-{}", uuid::Uuid::new_v4()));
        let store = Store::open(fixture).unwrap();
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../FlashGameDownloader/library/offical-100003.zip");
        let source = std::fs::read(file).unwrap();
        let mut source = ZipArchive::new(Cursor::new(source.as_slice())).unwrap();
        let swf = read(&mut source, "game.swf", MAX_SWF).unwrap();
        use std::io::Write;
        let mut package = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        package.start_file("game.json", options).unwrap();
        package
            .write_all(br#"{"id":"offical-100003","resources":["levels/sample.xml"]}"#)
            .unwrap();
        package.start_file("game.swf", options).unwrap();
        package.write_all(&swf).unwrap();
        package
            .start_file("resources/levels/sample.xml", options)
            .unwrap();
        package.write_all(b"<level/>").unwrap();
        let bytes = package.finish().unwrap().into_inner();
        assert!(install_official(&store, "offical-100004", "错误编号".into(), &bytes).is_err());
        install_official(&store, "offical-100003", "最后的忍者".into(), &bytes).unwrap();
        store
            .with(|library| {
                let games = library.list()?;
                assert_eq!(games[0].id, "offical-100003");
                assert!(games[0].playable);
                let resource = "resources/levels/sample.xml";
                assert!(library.read_media("offical-100003", resource).is_some());
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn imports_four_reference_games_and_uninstalls_missing_swf() {
        let fixture = std::env::temp_dir().join(format!("flashbox-zip-{}", uuid::Uuid::new_v4()));
        let store = Store::open(fixture.clone()).unwrap();
        let games =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../FlashGameDownloader/library");
        if !games.join("offical-100000.zip").is_file() {
            return;
        }
        for (number, title, screenshots) in [
            (100000, "死神VS火影", 0),
            (100001, "入侵者2", 5),
            (100002, "老爹汉堡店", 0),
            (100003, "最后的忍者", 0),
        ] {
            let bytes = std::fs::read(games.join(format!("offical-{number}.zip"))).unwrap();
            let game = import(
                &store,
                ImportHeader {
                    game_id: None,
                    title: String::new(),
                },
                &bytes,
            )
            .unwrap();
            assert_eq!(game.metadata.title, title);
            assert!(game.installed && game.playable && game.logo_url.is_some());
            assert_eq!(game.screenshot_urls.len(), screenshots);
            store.with(|library| library.start(&game.id)).unwrap();
            if number == 100002 {
                let path = store.locations().unwrap().download_parent;
                std::fs::remove_file(path.join("uesr").join(&game.id).join("game.swf")).unwrap();
                store
                    .with(|library| {
                        let missing = library
                            .list()?
                            .into_iter()
                            .find(|item| item.id == game.id)
                            .unwrap();
                        assert!(missing.installed && !missing.playable);
                        library.uninstall(crate::contracts::UninstallRequest {
                            game_id: game.id.clone(),
                            delete_saves: false,
                        })?;
                        assert!(!library.list()?.iter().any(|item| item.id == game.id));
                        Ok(())
                    })
                    .unwrap();
            }
        }
        drop(store);
        let _ = std::fs::remove_dir_all(fixture);
    }
}
