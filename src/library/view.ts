// 游戏库路由组合，数据库负责游戏和收藏状态，播放器生命周期随页面。
import { mountHeader } from '../navigation/Header';
import { isAndroid, mountMobileNavigation } from '../navigation/MobileNavigation';
import { onSwipe } from '../shared/swipe';
import { appShell } from '../navigation/AppShell';
import { gameGrid } from './GameGrid';
import { mountHomePagination } from './HomePagination';
import { mountDropImport } from '../game/DropImport';
import { createHomeLibrary } from './HomeLibrary';
import { defaultSettings, mountSettings } from '../settings/Settings';
import { gameDetailPage } from '../game/GameDetailPage';
import { mountGamePlayer } from '../game/GamePlayerPage';
import { mountEditor } from '../game/LibraryEditor';
import { backend, describeError, enterGameFullscreen, isDesktop, windowAction } from '../api/backend';
import { showUninstall } from '../settings/Uninstall';
import { icon, iconButton } from '../shared/icon';
import { bundledGames } from './model';

type Page = 'home' | 'favorites' | 'local' | 'settings' | 'game' | 'player' | 'edit';
const utilityTitle = { settings: '设置', favorites: '收藏', local: '本地' } as const;
function utilityHeading(page: keyof typeof utilityTitle) {
  return `<header class="utility-page-tools">
    ${iconButton('arrow_left', '返回', 'utility-back', 'title="返回"')}
    <h1>${utilityTitle[page]}</h1>
  </header>`;
}

export function mountLibrary(root: HTMLElement): void {
  const desktop = isDesktop();
  let games = desktop ? [] : bundledGames;
  let page: Page = 'home';
  let selectedId = '';
  let detailOrigin: Page = 'home';
  let libraryScroll = 0;
  let query = '';
  let preferences = defaultSettings;
  let dispose: (() => void | Promise<void>) | undefined;
  let pendingLeave: Promise<void> | undefined;
  let player: ReturnType<typeof mountGamePlayer> | undefined;
  let ready = false;
  let paused = false;
  let leavingPlayer = false;
  let changePending = false;
  let restoreWindow: (() => Promise<void>) | undefined;
  let fullscreenPending: Promise<void> | undefined;
  let fullscreenExit: Promise<void> | undefined;
  root.innerHTML = appShell();
  const content = root.querySelector<HTMLElement>('.page-content')!;
  const navigation = root.querySelector<HTMLElement>('#navigation-host')!;
  if (isAndroid) {
    document.documentElement.dataset.platform = 'android';
    content.after(navigation);
  }
  const home = createHomeLibrary();
  const menu = document.createElement('div');
  menu.className = 'game-context-menu';
  menu.setAttribute('popover', 'auto');
  menu.setAttribute('role', 'group');
  menu.setAttribute('aria-label', '游戏操作');
  menu.innerHTML = `<button type="button" data-action="menu-launch">${icon('play')}启动</button>
    <button type="button" data-action="menu-uninstall" class="delete-action">${icon('trash')}卸载</button>`;
  root.append(menu);
  let menuGameId = '';
  const report = (error: unknown) => {
    let status = content.querySelector<HTMLElement>('[role=status]');
    if (!status) {
      status = document.createElement('p');
      status.className = 'game-operation-status';
      status.setAttribute('role', 'status');
      content.append(status);
    }
    status.textContent = describeError(error);
  };
  const readGames = async () => { games = await backend.listGames(); };
  const selected = () => games.find(game => game.id === selectedId);
  const restoreFullscreen = async () => {
    await fullscreenPending;
    if (restoreWindow) {
      await restoreWindow();
      restoreWindow = undefined;
      delete root.dataset.gameFullscreen;
    } else if (document.fullscreenElement?.classList.contains('player-stage')) {
      await document.exitFullscreen();
    }
  };
  const finishFullscreen = () => {
    fullscreenExit ??= restoreFullscreen().finally(() => { fullscreenExit = undefined; });
    return fullscreenExit;
  };
  const exitFullscreen = () => {
    if (leavingPlayer || fullscreenPending || (!restoreWindow && !document.fullscreenElement)) return;
    void finishFullscreen().then(() => {
      root.querySelector<HTMLButtonElement>('[data-action="player-fullscreen"]')?.focus();
    }).catch(report);
  };
  root.addEventListener('keydown', event => {
    if (event.key === 'Escape' && page === 'player') exitFullscreen();
  });
  const leave = () => {
    if (pendingLeave) return pendingLeave;
    const cleanup = dispose;
    dispose = undefined;
    const result = cleanup?.();
    if (result) pendingLeave = result.finally(() => { pendingLeave = undefined; });
    return pendingLeave;
  };
  const commitPage = (next: Page) => {
    if (menu.matches(':popover-open')) menu.hidePopover();
    page = next;
    content.scrollTop = 0;
    render();
  };
  let checkedDay = '';
  async function syncCatalog() {
    const now = new Date();
    const day = [
      now.getFullYear(),
      String(now.getMonth() + 1).padStart(2, '0'),
      String(now.getDate()).padStart(2, '0'),
    ].join('');
    if (!desktop || checkedDay === day) return;
    checkedDay = day;
    try {
      await backend.syncOfficialGames(day);
    } catch {
      checkedDay = '';
    }
    await readGames();
    if (page === 'home') render();
  }

  const navigate = (next: Page) => {
    if (next === 'player') void syncCatalog().catch(report);
    if (leavingPlayer) return;
    if (page === 'player') {
      leavingPlayer = true;
      void finishFullscreen().then(leave).then(async () => {
        if (isAndroid && desktop) await backend.setGameOrientation(false).catch(report);
        leavingPlayer = false;
        commitPage(next);
      }).catch(error => { leavingPlayer = false; report(error); });
      return;
    }
    if (next === 'player' && isAndroid && desktop) void backend.setGameOrientation(true).catch(report);
    commitPage(next);
  };
  const search = (value: string) => {
    query = value;
    if (page === 'home') home.update(games, query);
  };
  const header = isAndroid ? mountMobileNavigation(navigation, next => navigate(next as Page))
    : mountHeader(navigation, page, next => navigate(next as Page), search, async () => { await leave(); });
  const mobileSearch = document.createElement('input');
  mobileSearch.type = 'search';
  mobileSearch.className = 'mobile-game-search';
  mobileSearch.placeholder = '搜索游戏';
  mobileSearch.setAttribute('aria-label', '搜索游戏');
  mobileSearch.addEventListener('input', () => search(mobileSearch.value));
  const updateHeader = () => header.update({
    page,
    title: page === 'player' ? selected()?.title : undefined,
    ready,
    paused,
    query,
  });
  function render() {
    void leave();
    player = undefined;
    ready = false;
    paused = false;
    updateHeader();
    content.dataset.page = page;
    const game = selected();
    content.setAttribute('aria-label', page === 'player' || page === 'game' ? game?.title ?? '游戏' : '游戏库');
    if (page === 'home') {
      if (home.root.parentElement !== content) {
        mobileSearch.value = query;
        content.replaceChildren(...(isAndroid ? [mobileSearch, home.root] : [home.root]));
      }
      home.update(games, query, false);
      return;
    }
    if (page === 'favorites' || page === 'local') {
      const visible = games.filter(item =>
        (page !== 'favorites' || item.favorite) &&
        (page !== 'local' || (item.namespace === 'user' && item.installed)));
      content.innerHTML = utilityHeading(page) + (visible.length
        ? '<div class="utility-library"><div class="home-grid-viewport"><div class="game-grid home-grid" role="list"></div></div></div>'
        : gameGrid(visible, page));
      const panel = content.querySelector<HTMLElement>('.utility-library');
      if (panel) {
        const grid = panel.querySelector<HTMLElement>('.home-grid')!;
        const pager = mountHomePagination(panel, grid, matchMedia('(prefers-reduced-motion: reduce)'));
        const measure = () => {
          const bounds = content.getBoundingClientRect();
          const bottom = parseFloat(getComputedStyle(content).paddingBottom);
          pager.resize(bounds.bottom - panel.getBoundingClientRect().top - bottom, true);
        };
        pager.setGames(visible, false, false);
        measure();
        const observer = new ResizeObserver(measure);
        observer.observe(content);
        dispose = () => observer.disconnect();
      }
      return;
    }
    if (page === 'settings') {
      content.innerHTML = utilityHeading(page) + '<div></div>';
      dispose = mountSettings(content.lastElementChild as HTMLElement, {
        initial: preferences,
        onPreferences: next => {
          preferences = next;
          document.documentElement.dataset.theme = next.theme;
        },
        onLibraryChange: readGames,
      });
    } else if (!game) {
      navigate('home');
    } else if (page === 'game') {
      content.innerHTML = gameDetailPage(game);
    } else if (page === 'player') {
      player = mountGamePlayer(content, game, (isReady, isPaused) => {
        if (page !== 'player' || leavingPlayer) return;
        ready = isReady;
        paused = isPaused;
        updateHeader();
      }, exitFullscreen, handleShortcut, preferences);
      dispose = player.dispose;
    } else if (page === 'edit' && game.namespace === 'user') {
      mountEditor(content, game, async () => {
        await readGames();
        if (page === 'edit' && selectedId === game.id) navigate('game');
      });
    }
  }

  root.addEventListener('click', event => {
    const button = (event.target as Element).closest<HTMLButtonElement>('button');
    if (!button || button.disabled) return;
    const game = selected();
    const action = button.dataset.action;
    if (button.dataset.game && (page === 'home' || page === 'favorites' || page === 'local')) {
      detailOrigin = page;
      libraryScroll = content.scrollTop;
      selectedId = button.dataset.game;
      navigate('game');
    } else if (action === 'detail-back') {
      navigate(detailOrigin);
      content.scrollTop = libraryScroll;
    } else if (action === 'menu-launch' || action === 'menu-uninstall') {
      const item = games.find(entry => entry.id === menuGameId);
      menu.hidePopover();
      if (!item || (action === 'menu-launch' && !item.playable)) return;
      if (action === 'menu-uninstall') uninstall(item);
      else {
        detailOrigin = page;
        libraryScroll = content.scrollTop;
        selectedId = item.id;
        navigate('player');
      }
    } else if (action === 'uninstall-game' && game?.installed) uninstall(game);
    else if (action === 'install-game' && game && !changePending) {
      changePending = true;
      button.disabled = true;
      void backend.installGame(game.id).then(readGames).then(() => { if (page !== 'player') render(); })
        .catch(report)
        .finally(() => { changePending = false; button.disabled = false; });
    } else if (action === 'utility-back') {
      query = '';
      navigate('home');
      content.scrollTop = 0;
    } else if (action === 'back') {
      navigate('game');
    } else if (action === 'launch' && game?.playable) {
      navigate('player');
    }
    else if (action === 'edit-game' && game?.namespace === 'user') navigate('edit');
    else if (action === 'player-pause') player?.togglePause();
    else if (action === 'player-fullscreen') togglePlayerFullscreen();
    else if (action === 'favorite-game' && game && !changePending) {
      changePending = true;
      const update = desktop ? backend.setGameFavorite(game.id, !game.favorite).then(readGames)
        : Promise.resolve().then(() => { game.favorite = !game.favorite; });
      void update.then(() => {
        if (page !== 'game' || selectedId !== game.id || !button.isConnected) return;
        const favorite = Boolean(selected()?.favorite);
        button.setAttribute('aria-pressed', String(favorite));
        button.setAttribute('aria-label', favorite ? '取消收藏' : '收藏游戏');
        button.innerHTML = icon(favorite ? 'star_filled' : 'star');
      }).catch(report).finally(() => { changePending = false; });
    } else if (button.dataset.screenshot !== undefined && game) {
      const image = game.screenshotUrls[Number(button.dataset.screenshot)];
      const preview = content.querySelector<HTMLImageElement>('.detail-screenshot');
      if (!image || !preview) return;
      preview.src = image;
      content.querySelectorAll('[data-screenshot]').forEach(thumbnail => {
        thumbnail.setAttribute('aria-pressed', String(thumbnail === button));
      });
    }
  });
  if (isAndroid) {
    Object.assign(window, { flashboxAndroidBack: () => {
      const top = document.querySelector<HTMLDialogElement>('dialog[open]');
      if (top) {
        top.dispatchEvent(new Event('cancel', { cancelable: true }));
        return true;
      }
      if (document.fullscreenElement) { exitFullscreen(); return true; }
      if (page === 'home') return false;
      navigate(page === 'player' || page === 'edit' ? 'game' : page === 'game' ? detailOrigin : 'home');
      return true;
    } });
    onSwipe(content, (x, y, target) => {
      if (page !== 'game' || !target.closest('.detail-screenshot') || Math.abs(x) < Math.abs(y) * 1.3) return;
      const dots = Array.from(content.querySelectorAll<HTMLButtonElement>('[data-screenshot]'));
      if (dots.length < 2) return;
      const current = dots.findIndex(dot => dot.getAttribute('aria-pressed') === 'true');
      dots[(current + (x < 0 ? 1 : dots.length - 1)) % dots.length].click();
    });
  }

  function togglePlayerFullscreen() {
    if (page !== 'player' || leavingPlayer || fullscreenPending || fullscreenExit) return;
    if (restoreWindow || document.fullscreenElement) { exitFullscreen(); return; }
    const stage = content.querySelector<HTMLElement>('.player-stage')!;
    fullscreenPending = (desktop && !isAndroid
      ? enterGameFullscreen().then(restore => {
          restoreWindow = restore;
          root.dataset.gameFullscreen = '';
          stage.querySelector('iframe')?.focus();
        })
      : stage.requestFullscreen()
    ).finally(() => { fullscreenPending = undefined; });
    void fullscreenPending.catch(report);
  }
  function handleShortcut(code: string) {
    if (code === preferences.pauseKey) player?.togglePause();
    if (code === preferences.fullscreenKey) {
      if (page === 'player') togglePlayerFullscreen();
      else void windowAction('fullscreen').catch(report);
    }
  }
  function uninstall(game: NonNullable<ReturnType<typeof selected>>) {
    if (!desktop || !game.installed) return;
    showUninstall(game, async () => {
      await readGames();
      if (page === 'game' && !selected()) {
        navigate(detailOrigin);
        content.scrollTop = libraryScroll;
      } else if (page !== 'player') render();
    });
  }
  window.addEventListener('keydown', event => {
    if (event.defaultPrevented || event.isComposing || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    if (!/^F\d+$/.test(event.code) && (event.target as Element)?.closest?.('input,textarea,select,[contenteditable="true"]')) return;
    if (event.code !== preferences.fullscreenKey && !(page === 'player' && event.code === preferences.pauseKey)) return;
    event.preventDefault();
    if (!event.repeat) handleShortcut(event.code);
  });
  if (!isAndroid) mountDropImport(root, async () => {
    await readGames();
    if (page === 'home') home.update(games, query);
    else if (page === 'local') render();
  });
  if (desktop && !isAndroid) void backend.onBossHide(() => player?.pause()).catch(report);
  document.addEventListener('contextmenu', event => {
    event.preventDefault();
    const tile = (event.target as Element).closest<HTMLButtonElement>('button[data-game]');
    const game = games.find(item => item.id === tile?.dataset.game);
    if (!tile || !game) {
      if (menu.matches(':popover-open')) menu.hidePopover();
      return;
    }
    menuGameId = game.id;
    const anchor = tile.getBoundingClientRect();
    menu.style.left = Math.max(8, Math.min(event.clientX || anchor.left, innerWidth - 158)) + 'px';
    menu.style.top = Math.max(8, Math.min(event.clientY || anchor.bottom, innerHeight - 98)) + 'px';
    menu.querySelector<HTMLButtonElement>('[data-action="menu-launch"]')!.disabled = !game.playable;
    menu.querySelector<HTMLButtonElement>('[data-action="menu-uninstall"]')!.disabled = !desktop || !game.installed;
    if (!menu.matches(':popover-open')) menu.showPopover();
    menu.querySelector<HTMLButtonElement>('button:enabled')?.focus();
  });
  content.addEventListener('scroll', () => {
    if (menu.matches(':popover-open')) menu.hidePopover();
  }, { passive: true });

  document.documentElement.dataset.theme = preferences.theme;
  render();
  if (desktop) void Promise.all([readGames(), backend.getSettings()]).then(([, stored]) => {
    preferences = stored;
    document.documentElement.dataset.theme = stored.theme;
    if (page !== 'player') render();
  }).then(syncCatalog).catch(report);
}


