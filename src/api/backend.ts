// FlashBox 主窗口唯一的原生调用边界。
import { cursorPosition, getCurrentWindow, PhysicalPosition } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { invoke, isTauri } from '@tauri-apps/api/core';
import type { AppInfo, AppRelease, DropImportResult, GameMetadata, LibraryGame, LocationKind, Locations, PlaybackSession, SaveSlot, Settings } from './contracts';
export const isDesktop = (): boolean => isTauri();

async function call<T>(command: string, request?: unknown): Promise<T> {
  if (!isDesktop()) throw new Error('此操作需要桌面客户端');
  return invoke<T>(command, request === undefined ? {} : { request });
}
async function sendFile<T>(command: string, metadata: object, file: File, limit: number): Promise<T> {
  if (!isDesktop()) throw new Error('此操作需要桌面客户端');
  if (!file.size || file.size > limit) throw new Error('文件大小超出范围');
  const header = new TextEncoder().encode(JSON.stringify(metadata));
  const packet = new Uint8Array(4 + header.length + file.size);
  new DataView(packet.buffer).setUint32(0, header.length, true);
  packet.set(header, 4);
  packet.set(new Uint8Array(await file.arrayBuffer()), 4 + header.length);
  return invoke<T>(command, packet);
}
export function describeError(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string') return error.message;
  return '本地服务调用失败';
}
export const backend = {
  getAppInfo: () => call<AppInfo>('get_app_info'),
  getSettings: () => call<Settings>('get_settings'),
  updateSettings: (settings: Settings) => call<Settings>('update_settings', settings),
  captureShortcut: (recording: boolean) => call<void>('capture_shortcut', recording),
  installGame: (gameId: string) => call<void>('install_game', { gameId }),
  onImportHover: (callback: (visible: boolean) => void) =>
    listen<boolean>('flashbox-import-hover', event => callback(event.payload)),
  onImportResult: (callback: (result: DropImportResult) => void) =>
    listen<DropImportResult>('flashbox-import-result', event => callback(event.payload)),
  onBossHide: (callback: () => void) => listen('flashbox-boss-hide', callback),
  getLocations: () => call<Locations>('get_locations'),
  chooseLocation: (kind: LocationKind) => call<string | null>('choose_location', kind),
  openLocation: (kind: LocationKind, selected?: string) => call<void>('open_location', { kind, selected }),
  moveLocations: (paths: Locations) => call<Locations>('move_locations', paths),
  resetSettings: () => call<Locations>('reset_settings'),
  factoryReset: () => call<void>('factory_reset'),
  installAppUpdate: (version: string) => invoke<void>("install_app_update", { version }),
  checkUpdate: () => call<AppRelease | null>('check_update'),
  syncOfficialGames: (day: string) => call<void>("sync_official_games", day),
  listGames: () => call<LibraryGame[]>('list_games'),
  listSaveSlots: (gameId: string) => call<SaveSlot[]>('list_save_slots', { gameId }),
  deleteSaveSlot: (gameId: string, key: string) => call<void>('delete_save_slot', { gameId, key }),
  uninstallGame: (gameId: string, deleteSaves: boolean) => call<void>('uninstall_game', { gameId, deleteSaves }),
  setGameLogo: (gameId: string, file: File) =>
    sendFile<void>('set_game_logo', { gameId }, file, 4 * 1024 * 1024),
  updateGameMetadata: (gameId: string, metadata: GameMetadata) =>
    call<void>('update_game_metadata', { gameId, metadata }),
  setGameFavorite: (gameId: string, favorite: boolean) => call<void>('set_game_favorite', { gameId, favorite }),
  setGameOrientation: (landscape: boolean) => call<void>('set_game_orientation', { landscape }),
  startGame: (gameId: string) => call<PlaybackSession>('start_game', { gameId }),
  confirmGamePlayed: (gameId: string, sessionId: string) => call<void>('confirm_game_played', { gameId, sessionId }),
  stopGame: (gameId: string, sessionId: string) => call<void>('stop_game', { gameId, sessionId }),
  writeGameSave: (gameId: string, sessionId: string, key: string, data: string | null) =>
    call<void>('write_game_save', { gameId, sessionId, key, data }),
};

export async function enterGameFullscreen(): Promise<() => Promise<void>> {
  const window = getCurrentWindow();
  const wasFullscreen = await window.isFullscreen();
  if (!wasFullscreen) await window.setFullscreen(true);
  return async () => {
    if (!wasFullscreen) await window.setFullscreen(false);
  };
}

export async function windowAction(action: string, drag?: { anchor: number; top: number; held: () => boolean }): Promise<void> {
  if (!isDesktop()) return;
  const window = getCurrentWindow();
  if (action === 'fullscreen') await window.setFullscreen(!(await window.isFullscreen()));
  if (action === 'minimize') await window.minimize();
  if (action === 'maximize') await window.toggleMaximize();
  if (action === 'close') await window.close();
  if (action === 'drag' && drag && drag.held()) {
    const [fullscreen, maximized] = await Promise.all([window.isFullscreen(), window.isMaximized()]);
    if (!drag.held()) return;
    if (fullscreen) await window.setFullscreen(false);
    if (maximized || (fullscreen && await window.isMaximized())) await window.unmaximize();
    if (fullscreen || maximized) {
      const [cursor, size] = await Promise.all([cursorPosition(), window.outerSize()]);
      await window.setPosition(new PhysicalPosition(
        Math.round(cursor.x - size.width * drag.anchor),
        Math.round(cursor.y - drag.top * devicePixelRatio),
      ));
    }
    if (drag.held()) await window.startDragging();
  }
}


