// Android 底部导航和播放器控制共享现有路由与操作。
import { icon } from '../shared/icon';

export const isAndroid = /Android/i.test(navigator.userAgent);

export function mountMobileNavigation(host: HTMLElement, navigate: (page: string) => void) {
  const tabs = [['home', '游戏库', 'play'], ['favorites', '收藏', 'star'],
    ['settings', '设置', 'settings']];
  host.innerHTML = `<nav class="mobile-nav" aria-label="功能页面">${tabs.map(([page, label, name]) =>
    `<button type="button" data-mobile-page="${page}">${icon(name)}<span>${label}</span></button>`).join('')}</nav>
    <div class="mobile-player-controls" hidden>
      <button type="button" data-action="back">${icon('arrow_left')}返回</button>
      <button type="button" data-action="player-pause"></button>
      <button type="button" data-action="player-fullscreen">全屏</button>
    </div>`;
  const nav = host.querySelector('nav')!;
  const controls = host.querySelector<HTMLElement>('.mobile-player-controls')!;
  const pause = controls.querySelector<HTMLButtonElement>('[data-action="player-pause"]')!;
  nav.addEventListener('click', event => {
    const button = (event.target as Element).closest<HTMLButtonElement>('[data-mobile-page]');
    if (button?.dataset.mobilePage) navigate(button.dataset.mobilePage);
  });
  return {
    update({ page, ready, paused }: { page: string; ready: boolean; paused: boolean }) {
      nav.hidden = page === 'player';
      controls.hidden = page !== 'player';
      nav.querySelectorAll<HTMLButtonElement>('button').forEach(button =>
        button.setAttribute('aria-current', button.dataset.mobilePage === page ? 'page' : 'false'));
      pause.disabled = !ready;
      pause.innerHTML = paused ? icon('play') + '继续' : icon('pause') + '暂停';
      pause.setAttribute('aria-pressed', String(paused));
    },
  };
}

