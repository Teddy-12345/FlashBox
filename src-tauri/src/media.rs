// 只读游戏资源协议，按受限路由提供播放器运行时、游戏和平台图像。
use crate::library::{media_url, valid_id, valid_image};
use tauri::{
    http::{Request, Response},
    AppHandle, Manager, Runtime,
};

pub fn asset<R: Runtime>(app: &AppHandle<R>, path: &str) -> Option<Vec<u8>> {
    #[cfg(debug_assertions)]
    if let Ok(bytes) = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../assets/runtime")
            .join(path),
    ) {
        return Some(bytes);
    }
    app.asset_resolver()
        .get(path.into())
        .map(|value| value.bytes)
}

pub fn respond<R: Runtime>(app: &AppHandle<R>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let path = request.uri().path();
    let parts: Vec<_> = path.trim_start_matches('/').split('/').collect();
    let bytes = if request.method() != "GET" {
        None
    } else {
        match parts.as_slice() {
            ["runtime", "player.html"] => asset(app, "player/player.html"),
            ["runtime", "player.js"] => asset(app, "player/player.js"),
            ["runtime", "player.css"] => asset(app, "player/player.css"),
            ["runtime", name]
                if matches!(
                    *name,
                    "ruffle.js"
                        | "core.ruffle.16d61072ac7fdc4d5013.js"
                        | "core.ruffle.994eeef0a471a88cd0e3.js"
                        | "172de42e6619eac8f371.wasm"
                        | "878d548199cddef07035.wasm"
                ) =>
            {
                asset(app, &format!("ruffle/{name}"))
            }
            ["compat", "final-ninja", "levels", "ae2beeaff0b55fac7a47a461fa1abd9e.xml"] => asset(
                app,
                "compat/final-ninja/levels/ae2beeaff0b55fac7a47a461fa1abd9e.xml",
            ),
            ["games", id, name]
                if id.starts_with("offical-") && valid_id(id) && valid_image(name) =>
            {
                asset(app, &format!("game-library/{id}/{name}")).or_else(|| {
                    app.try_state::<crate::storage::Store>().and_then(|store| {
                        store
                            .with(|library| Ok(library.read_media(id, name)))
                            .ok()
                            .flatten()
                    })
                })
            }
            ["games", id, "resources", path @ ..] if valid_id(id) => {
                let name = path.join("/");
                if !crate::library::valid_resource(&name) {
                    None
                } else {
                    app.try_state::<crate::storage::Store>().and_then(|store| {
                        store
                            .with(
                                |library| Ok(library.read_media(id, &format!("resources/{name}"))),
                            )
                            .ok()
                            .flatten()
                    })
                }
            }
            ["games", id, name] => app.try_state::<crate::storage::Store>().and_then(|store| {
                store
                    .with(|library| Ok(library.read_media(id, name)))
                    .ok()
                    .flatten()
            }),
            _ => None,
        }
    };
    let content_type = match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "application/javascript",
        Some("css") => "text/css",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("txt") => "text/plain",
        Some("mp3") => "audio/mpeg",
        Some("xml") => "application/xml",
        Some("swf") => "application/x-shockwave-flash",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    };
    let media_origin = media_url("").trim_end_matches('/').to_owned();
    Response::builder().status(if bytes.is_some() {200} else {404})
        .header("Content-Type", content_type)
        .header("Access-Control-Allow-Origin", "*")
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-store")
        .header("Content-Security-Policy", format!("default-src 'none'; script-src {media_origin} 'wasm-unsafe-eval'; style-src {media_origin} 'unsafe-inline'; connect-src {media_origin}; img-src {media_origin} data: blob:; media-src blob:; worker-src blob:"))
        .body(bytes.unwrap_or_default()).expect("fixed resource headers")
}

