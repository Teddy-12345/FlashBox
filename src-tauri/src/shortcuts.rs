// 复用 WebTV 的消息线程模型，注册老板键并在录入期间暂停监听。
use crate::{contracts::AppResult as Result, library::failure};

fn boss_key_code(key: &str) -> Result<u32> {
    if let Some(letter) = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
    {
        if let [byte] = letter.as_bytes() {
            if byte.is_ascii_uppercase() || byte.is_ascii_digit() {
                return Ok(u32::from(*byte));
            }
        }
    }
    match key {
        "ArrowUp" => Ok(0x26),
        "ArrowDown" => Ok(0x28),
        "PageUp" => Ok(0x21),
        "PageDown" => Ok(0x22),
        _ => key
            .strip_prefix('F')
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|n| (2..=11).contains(n))
            .map(|n| 0x6f + n)
            .ok_or_else(|| failure("SHORTCUT", "此键不能作为 Windows 老板键")),
    }
}
#[cfg(windows)]
mod native {
    use super::*;
    use std::{
        sync::{mpsc, Arc},
        time::Duration,
    };
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        System::Threading::GetCurrentThreadId,
        UI::{
            Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS},
            WindowsAndMessaging::{
                GetMessageW, PeekMessageW, PostThreadMessageW, MSG, PM_NOREMOVE, WM_APP, WM_HOTKEY,
            },
        },
    };
    enum Request {
        Set(String, mpsc::Sender<Result<()>>),
        Suspend(bool, mpsc::Sender<Result<()>>),
        Stop,
    }
    pub struct Hotkeys {
        sender: mpsc::Sender<Request>,
        thread: u32,
    }
    impl Hotkeys {
        pub fn new(callback: impl Fn() + Send + Sync + 'static) -> Result<Self> {
            let (tx, rx) = mpsc::channel();
            let (ready_tx, ready_rx) = mpsc::channel();
            let callback = Arc::new(callback);
            std::thread::spawn(move || unsafe {
                let mut message = MSG::default();
                let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
                let _ = ready_tx.send(GetCurrentThreadId());
                let mut active: Option<(i32, String)> = None;
                let mut configured: Option<String> = None;
                while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                    if message.message == WM_HOTKEY
                        && active
                            .as_ref()
                            .is_some_and(|a| a.0 == message.wParam.0 as i32)
                    {
                        callback();
                    }
                    if message.message == WM_APP + 1 {
                        while let Ok(request) = rx.try_recv() {
                            match request {
                                Request::Stop => {
                                    if let Some((id, _)) = active.take() {
                                        let _ = UnregisterHotKey(None, id);
                                    }
                                    return;
                                }
                                Request::Set(key, reply) => {
                                    if active.as_ref().is_some_and(|a| a.1 == key) {
                                        let _ = reply.send(Ok(()));
                                        continue;
                                    }
                                    let next = if active.as_ref().is_some_and(|a| a.0 == 1) {
                                        2
                                    } else {
                                        1
                                    };
                                    let result = boss_key_code(&key).and_then(|vk| {
                                        RegisterHotKey(None, next, HOT_KEY_MODIFIERS(0x4000), vk)
                                            .map_err(|_| {
                                                failure("SHORTCUT", "该老板键已被其他软件占用")
                                            })
                                    });
                                    if result.is_ok() {
                                        if let Some((id, _)) = active.take() {
                                            let _ = UnregisterHotKey(None, id);
                                        }
                                        configured = Some(key.clone());
                                        active = Some((next, key));
                                    }
                                    let _ = reply.send(result);
                                }
                                Request::Suspend(paused, reply) => {
                                    let result = if paused {
                                        if let Some((id, _)) = active.take() {
                                            let _ = UnregisterHotKey(None, id);
                                        }
                                        Ok(())
                                    } else if active.is_none() {
                                        if let Some(key) = configured.as_ref() {
                                            boss_key_code(key)
                                                .and_then(|vk| {
                                                    RegisterHotKey(
                                                        None,
                                                        1,
                                                        HOT_KEY_MODIFIERS(0x4000),
                                                        vk,
                                                    )
                                                    .map_err(|_| {
                                                        failure(
                                                            "SHORTCUT",
                                                            "老板键已被其他软件占用",
                                                        )
                                                    })
                                                })
                                                .map(|()| {
                                                    active = Some((1, key.clone()));
                                                })
                                        } else {
                                            Ok(())
                                        }
                                    } else {
                                        Ok(())
                                    };
                                    let _ = reply.send(result);
                                }
                            }
                        }
                    }
                }
                if let Some((id, _)) = active {
                    let _ = UnregisterHotKey(None, id);
                }
            });
            let thread = ready_rx
                .recv_timeout(Duration::from_secs(2))
                .map_err(|_| failure("SHORTCUT", "快捷键线程未就绪"))?;
            Ok(Self { sender: tx, thread })
        }
        pub fn configure(&self, key: &str) -> Result<()> {
            boss_key_code(key)?;
            let (tx, rx) = mpsc::channel();
            self.sender
                .send(Request::Set(key.into(), tx))
                .map_err(|_| failure("SHORTCUT", "快捷键服务已停止"))?;
            unsafe { PostThreadMessageW(self.thread, WM_APP + 1, WPARAM(0), LPARAM(0)) }
                .map_err(|_| failure("SHORTCUT", "快捷键服务不可用"))?;
            rx.recv_timeout(Duration::from_secs(2))
                .map_err(|_| failure("SHORTCUT", "快捷键更新超时"))?
        }
        pub fn suspend(&self, paused: bool) -> Result<()> {
            let (tx, rx) = mpsc::channel();
            self.sender
                .send(Request::Suspend(paused, tx))
                .map_err(|_| failure("SHORTCUT", "快捷键服务已停止"))?;
            unsafe { PostThreadMessageW(self.thread, WM_APP + 1, WPARAM(0), LPARAM(0)) }
                .map_err(|_| failure("SHORTCUT", "快捷键服务不可用"))?;
            rx.recv_timeout(Duration::from_secs(2))
                .map_err(|_| failure("SHORTCUT", "快捷键更新超时"))?
        }
    }
    impl Drop for Hotkeys {
        fn drop(&mut self) {
            let _ = self.sender.send(Request::Stop);
            unsafe {
                let _ = PostThreadMessageW(self.thread, WM_APP + 1, WPARAM(0), LPARAM(0));
            }
        }
    }
}
#[cfg(windows)]
pub use native::Hotkeys;
#[cfg(not(windows))]
pub struct Hotkeys;
#[cfg(not(windows))]
impl Hotkeys {
    pub fn new(_: impl Fn() + Send + Sync + 'static) -> Result<Self> {
        Ok(Self)
    }
    pub fn configure(&self, key: &str) -> Result<()> {
        boss_key_code(key).map(|_| ())
    }
    pub fn suspend(&self, _: bool) -> Result<()> {
        Ok(())
    }
}
