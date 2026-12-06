// 原生拖放只接收系统交给主窗口的路径，逐项校验后导入玩家游戏库。
use crate::{
    contracts::{AppResult, LibraryGame},
    library::{failure, ImportHeader, MAX_SWF},
    storage::Store,
};
use serde::Serialize;
use std::{fs::File, io::Read, path::Path};
use tauri::{DragDropEvent, Emitter, Manager, Window, WindowEvent};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportResult {
    added: usize,
    errors: Vec<String>,
}

fn import_file(store: &Store, path: &Path) -> AppResult<LibraryGame> {
    let bad_file = || failure("INVALID_SWF", "请选择有效的 SWF 或 ZIP 文件");
    if !path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("swf") || ext.eq_ignore_ascii_case("zip"))
    {
        return Err(bad_file());
    }
    let metadata = path.symlink_metadata().map_err(|_| bad_file())?;
    if !metadata.is_file() || metadata.len() > MAX_SWF as u64 {
        return Err(failure("INVALID_SWF", "仅支持 64 MiB 以内的游戏文件"));
    }
    let file = File::open(path).map_err(|_| failure("READ_FILE", "无法读取此文件"))?;
    let mut bytes = Vec::new();
    file.take(MAX_SWF as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| failure("READ_FILE", "无法读取此文件"))?;
    let title: String = path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("未命名游戏")
        .trim()
        .chars()
        .take(120)
        .collect();
    let title = if title.is_empty() {
        "未命名游戏".into()
    } else {
        title
    };
    crate::import_package::import(
        store,
        ImportHeader {
            game_id: None,
            title,
        },
        &bytes,
    )
}

// 检查影片头及标签边界，避免只有文件头或解压不完整的数据进入游戏库。
pub(crate) fn has_swf_tags(bytes: &[u8]) -> bool {
    let Some(header) = bytes.get(..8) else {
        return false;
    };
    let declared = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    if !(16..=MAX_SWF).contains(&declared) || header[3] == 0 {
        return false;
    }
    let decoded;
    let body = match &header[..3] {
        b"FWS" if bytes.len() == declared => &bytes[8..],
        b"CWS" if bytes.len() <= MAX_SWF => {
            let mut read = flate2::read::ZlibDecoder::new(&bytes[8..]).take((declared - 7) as u64);
            let mut data = Vec::new();
            if read.read_to_end(&mut data).is_err() || data.len() != declared - 8 {
                return false;
            }
            decoded = data;
            &decoded
        }
        _ => return false,
    };
    let rect_bits = usize::from(body[0] >> 3);
    if rect_bits == 0 {
        return false;
    }
    let mut position = (5 + 4 * rect_bits).div_ceil(8) + 4;
    while let Some(raw) = body.get(position..position + 2) {
        let tag = u16::from_le_bytes(raw.try_into().unwrap());
        position += 2;
        if tag == 0 {
            return true;
        }
        let mut length = usize::from(tag & 63);
        if length == 63 {
            let Some(raw) = body.get(position..position + 4) else {
                return false;
            };
            length = u32::from_le_bytes(raw.try_into().unwrap()) as usize;
            position += 4;
        }
        if length > body.len().saturating_sub(position) {
            return false;
        }
        position += length;
    }
    false
}

pub fn handle<R: tauri::Runtime>(window: &Window<R>, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    let WindowEvent::DragDrop(event) = event else {
        return;
    };
    match event {
        DragDropEvent::Enter { .. } => {
            let _ = window.emit("flashbox-import-hover", true);
        }
        DragDropEvent::Leave => {
            let _ = window.emit("flashbox-import-hover", false);
        }
        DragDropEvent::Drop { paths, .. } => {
            let _ = window.emit("flashbox-import-hover", false);
            let paths = paths.clone();
            let window = window.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let store = window.state::<Store>();
                let mut result = ImportResult {
                    added: 0,
                    errors: Vec::new(),
                };
                for path in paths {
                    match import_file(&store, &path) {
                        Ok(_) => result.added += 1,
                        Err(error) => {
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            result.errors.push(format!("{name}：{}", error.message));
                        }
                    }
                }
                let _ = window.emit("flashbox-import-result", result);
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_drop_and_assigns_user_id() {
        let fixture = std::env::temp_dir().join(format!("flashbox-drop-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&fixture).unwrap();
        let store = Store::open(fixture.join("store")).unwrap();
        let path = fixture.join("坏文件.swf");
        std::fs::write(&path, b"FWS\x08\x10\0\0\0\0\0\0\0\0\0\0\0").unwrap();
        assert!(import_file(&store, &path).is_err());
        assert!(store.with(|library| library.list()).unwrap().is_empty());
        let game = import_file(
            &store,
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../assets/runtime/game-library/offical-000001/game.swf"),
        )
        .unwrap();
        assert_eq!(game.id, "user-000001");
        assert!(game.playable);
        drop(store);
        let _ = std::fs::remove_dir_all(fixture);
    }
}
