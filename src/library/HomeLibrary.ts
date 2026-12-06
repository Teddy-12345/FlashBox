// 首页保留轮播与网格节点，搜索时按位置和透明度过渡。
import { icon } from '../shared/icon';
import { onSwipe } from '../shared/swipe';
import type { LibraryGame } from '../api/contracts';
import { mountHomePagination } from './HomePagination';
import { mountShowcase } from './HomeShowcase';
import './HomeLibrary.css';

export function createHomeLibrary() {
  const root = document.createElement('div');
  const darkWordmark = new URL('../../assets/branding/logo-full-dark.svg', import.meta.url).href;
  root.innerHTML = `<div class="home-feature"><section class="home-showcase" aria-label="展示轮播"></section></div>
    <div class="home-library-divider">
      <img class="brand-light" src="/branding/logo-full.png" alt="FlashBox" draggable="false" />
      <img class="brand-dark" src="${darkWordmark}" alt="FlashBox" draggable="false" />
      <details class="home-category">
        <summary class="ui-button">分类 ${icon('chevron_up')}</summary>
        <div class="home-category-panel"><span>全部游戏</span></div>
      </details>
    </div>
    <div class="home-grid-viewport"><div class="game-grid home-grid" role="list"></div></div>
    <div class="home-no-results" role="status" aria-label="暂无匹配游戏" hidden>${icon('search')}</div>`;
  const feature = root.querySelector<HTMLElement>('.home-feature')!;
  const grid = root.querySelector<HTMLElement>('.home-grid')!;
  const empty = root.querySelector<HTMLElement>('.home-no-results')!;
  const scrollShowcase = mountShowcase(feature.querySelector('section')!);
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  root.className = 'home-library';
  const pagination = mountHomePagination(root, grid, reduce);
  const timing = { duration: 640, easing: 'cubic-bezier(.16,1,.3,1)' };
  const divider = root.querySelector<HTMLElement>('.home-library-divider')!;
  let query = '';
  let collapsedByWheel = false;
  let collapsed = false;
  let lastWheel = -Infinity;
  let lastDirection = 0;
  let collapse: Animation | undefined;
  let host: HTMLElement | null = null;

  function measure() {
    if (!host || !root.isConnected) return;
    const style = getComputedStyle(host);
    const padding = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
    const dividerHeight = divider.offsetHeight + parseFloat(getComputedStyle(divider).marginBottom);
    const featureHeight = collapsed ? 0 : feature.scrollHeight;
    const searchHeight = host.querySelector('.mobile-game-search')?.getBoundingClientRect().height ?? 0;
    const mobile = searchHeight > 0;
    pagination.resize(host.clientHeight - padding - dividerHeight - featureHeight - (mobile ? searchHeight + 12 : 0),
      collapsedByWheel || (mobile && Boolean(query)));
  }
  const observer = new ResizeObserver(measure);
  observer.observe(divider);

  function updateFeature(animate: boolean) {
    const next = collapsedByWheel || Boolean(query);
    if (next === collapsed) return;
    const start = feature.getBoundingClientRect().height;
    const opacity = getComputedStyle(feature).opacity;
    collapse?.cancel();
    collapsed = next;
    feature.toggleAttribute('inert', next);
    feature.classList.toggle('is-searching', next);
    if (animate && !reduce.matches) {
      collapse = feature.animate([
        { height: start + 'px', opacity },
        { height: (next ? 0 : feature.scrollHeight) + 'px', opacity: next ? 0 : 1 },
      ], timing);
    }
    measure();
  }

  function handleWheel(event: WheelEvent) {
    if (root.parentElement !== host) return;
    if (event.ctrlKey) return;
    const target = event.target;
    if (target instanceof Element && target.closest('input, .home-category-panel')) return;
    if (query) return;
    const dividerBounds = divider.getBoundingClientRect();
    if (!collapsed && event.clientY < dividerBounds.top + dividerBounds.height / 2) {
      scrollShowcase(event);
      return;
    }
    if (Math.abs(event.deltaY) <= Math.abs(event.deltaX)) return;
    event.preventDefault();
    event.stopPropagation();
    const now = performance.now();
    const direction = Math.sign(event.deltaY);
    const newGesture = direction !== lastDirection || now - lastWheel > 170;
    lastDirection = direction;
    lastWheel = now;
    if (!newGesture) return;
    collapsedByWheel = event.deltaY > 0;
    updateFeature(true);
  }

  onSwipe(root, (x, y) => {
    if (query || Math.abs(y) < Math.abs(x) * 1.3) return;
    collapsedByWheel = y < 0;
    updateFeature(true);
  });
  return { root, update(games: LibraryGame[], value: string, animate = true) {
    const nextHost = root.parentElement;
    if (nextHost !== host) {
      if (host) {
        observer.unobserve(host);
        host.removeEventListener('wheel', handleWheel, true);
      }
      host = nextHost;
      if (host) {
        observer.observe(host);
        host.addEventListener('wheel', handleWheel, { capture: true, passive: false });
      }
    }
    const nextQuery = value.trim().normalize('NFKC').toLocaleLowerCase();
    const changedQuery = nextQuery !== query;
    query = nextQuery;
    updateFeature(animate);
    const filtered = games.filter(game => game.namespace === 'offical' && game.title.normalize('NFKC').toLocaleLowerCase().includes(query));
    const count = pagination.setGames(filtered, changedQuery, animate);
    empty.hidden = count > 0;
    measure();
  } };
}
