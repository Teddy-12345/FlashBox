// 三级播放页在不透明沙箱中运行，主界面按会话身份转交存档。
import { backend, isDesktop } from '../api/backend';
import type { LibraryGame, PlaybackSession, Settings } from '../api/contracts';
import { isAndroid } from '../navigation/MobileNavigation';
import { touchProfile } from './TouchProfile';
import { icon } from '../shared/icon';
import './GamePlayerPage.css';

export function mountGamePlayer(host: HTMLElement, game: LibraryGame, updatePlayback: (ready: boolean, paused: boolean) => void, exitFullscreen: () => void, onShortcut: (code: string) => void, preferences: Settings) {
  host.innerHTML = `<div class="player-stage" aria-label="游戏播放窗口"><div class="player-status" role="status" aria-label="加载游戏">${icon('play')}</div></div>`;
  const stage = host.querySelector<HTMLElement>('.player-stage')!;
  const frame = document.createElement('iframe');
  frame.setAttribute('aria-label', game.title);
  frame.sandbox.add('allow-scripts');
  frame.allow = 'autoplay';
  let session: PlaybackSession | undefined;
  let closed = false;
  let writes = Promise.resolve();
  let flush: (() => void) | undefined;
  let focusCheck = 0;
  const desktop = isDesktop();
  const touch = isAndroid ? touchProfile(game) : undefined;
  let forcePaused = false;
  const syncBackground = () => {
    if (!preferences.pauseInBackground || !session) return;
    frame.contentWindow?.postMessage({
      type: 'flashbox-background',
      sessionId: session.sessionId,
      hidden: document.hidden || !document.hasFocus(),
    }, '*');
  };
  const queueBackground = () => {
    window.clearTimeout(focusCheck);
    focusCheck = window.setTimeout(syncBackground, 0);
  };
  const showError = (error?: unknown) => {
    if (!closed) {
      stage.innerHTML = `<div class="player-status" role="status" aria-label="游戏加载失败">${icon('warning')}</div>`;
      updatePlayback(false, false);
    }
    if (error) console.error(error);
  };
  const message = (event: MessageEvent) => {
    const payload = event.data;
    if (!session || event.source !== frame.contentWindow || payload?.sessionId !== session.sessionId) return;
    const { sessionId } = session;
    if (payload.type === 'flashbox-touch-profile') touch?.save(payload.profile);
    if (payload.type === 'flashbox-flushed') flush?.();
    if (payload.type === 'flashbox-exit-fullscreen') exitFullscreen();
    if (payload.type === 'flashbox-shortcut' && typeof payload.code === 'string') onShortcut(payload.code);
    if (payload.type === 'flashbox-ready') {
      stage.dataset.ready = 'true';
      updatePlayback(true, forcePaused);
      if (forcePaused) frame.contentWindow?.postMessage({ type: 'flashbox-pause', sessionId }, '*');
      syncBackground();
      if (desktop) void backend.confirmGamePlayed(game.id, sessionId).catch(console.error);
    }
    if (payload.type === 'flashbox-pause-state' && typeof payload.paused === 'boolean') {
      const existing = stage.querySelector('.player-pause-overlay');
      if (payload.paused && !existing) {
        const overlay = document.createElement('button');
        overlay.type = 'button';
        overlay.className = 'player-pause-overlay';
        overlay.dataset.action = 'player-pause';
        overlay.setAttribute('aria-label', '继续游戏');
        overlay.innerHTML = '<img src="/player/pause-overlay.svg" alt="" draggable="false">';
        stage.append(overlay);
      } else if (!payload.paused) {
        existing?.remove();
      }
      updatePlayback(true, payload.paused);
    }
    if (payload.type === 'flashbox-error') showError();
    if (payload.type === 'flashbox-save' && desktop &&
        typeof payload.key === 'string' && (payload.data === null || typeof payload.data === 'string')) {
      writes = writes.then(() => backend.writeGameSave(game.id, sessionId, payload.key, payload.data))
        .catch(error => {
          stage.dataset.saveError = 'true';
          if (!closed && !stage.querySelector('.save-warning')) {
            const warning = document.createElement('span');
            warning.className = 'save-warning';
            warning.setAttribute('role', 'status');
            warning.setAttribute('aria-label', '存档未写入');
            warning.innerHTML = icon('warning');
            stage.append(warning);
          }
          console.error(error);
        });
    }
  };
  const start: Promise<PlaybackSession> = desktop ? backend.startGame(game.id) : Promise.resolve({
    sessionId: crypto.randomUUID(), frameUrl: '/player/player.html',
    gameUrl: new URL(`/game-library/${game.id}/game.swf`, location.origin).href, saves: {},
  });
  window.addEventListener('message', message);
  document.addEventListener('visibilitychange', queueBackground);
  window.addEventListener('focus', queueBackground);
  window.addEventListener('blur', queueBackground);
  void start.then(result => {
    if (closed) {
      if (desktop) void backend.stopGame(game.id, result.sessionId).catch(console.error);
      return;
    }
    session = result;
    frame.addEventListener('load', () => {
      frame.contentWindow?.postMessage({ type: 'flashbox-init', ...result, touch: touch?.load(), shortcutKeys: isAndroid ? [] : [preferences.pauseKey, preferences.fullscreenKey] }, '*');
    }, { once: true });
    frame.src = result.frameUrl;
    stage.replaceChildren(frame);
  }).catch(showError);
  const dispose = async () => {
    if (desktop && session && frame.isConnected) {
      const { sessionId } = session;
      await new Promise<void>(resolve => {
        const timer = window.setTimeout(resolve, 300);
        flush = () => { window.clearTimeout(timer); resolve(); };
        frame.contentWindow?.postMessage({ type: 'flashbox-flush', sessionId }, '*');
      });
      await writes;
    }
    closed = true;
    window.clearTimeout(focusCheck);
    document.removeEventListener('visibilitychange', queueBackground);
    window.removeEventListener('focus', queueBackground);
    window.removeEventListener('blur', queueBackground);
    window.removeEventListener('message', message);
    if (desktop && session) {
      await backend.stopGame(game.id, session.sessionId).catch(console.error);
    }
  };
  return {
    dispose,
    pause() {
      forcePaused = true;
      if (session && !closed) frame.contentWindow?.postMessage({ type: 'flashbox-pause', sessionId: session.sessionId }, '*');
    },
    togglePause() {
      if (session && !closed && stage.dataset.ready === 'true') {
        frame.contentWindow?.postMessage({ type: 'flashbox-toggle-pause', sessionId: session.sessionId }, '*');
      }
    },
  };
}
