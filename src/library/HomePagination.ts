// 按窗口可用空间分页，翻页时前后网格使用相反方向进出。
import type { LibraryGame } from '../api/contracts';
import { gameTile } from './GameGrid';
import { icon } from '../shared/icon';
import { onSwipe } from '../shared/swipe';

export function mountHomePagination(root: HTMLElement, grid: HTMLElement, reduce: MediaQueryList) {
  const viewport = grid.parentElement!;
  const controls = document.createElement('form');
  controls.className = 'home-pager';
  controls.setAttribute('aria-label', '游戏库分页');
  controls.hidden = true;
  controls.innerHTML = `
    <button type="button" data-page-step="-1" aria-label="上一页">${icon('arrow_left')}</button>
    <div class="pager-position"><label><span class="sr-only">跳转页码</span><input type="number" inputmode="numeric" min="1" step="1" required></label>
    <span class="pager-total" aria-live="polite"></span></div>
    <button type="button" data-page-step="1" aria-label="下一页">${icon('arrow_left')}</button>`;
  root.append(controls);
  const input = controls.querySelector('input')!;
  const total = controls.querySelector<HTMLElement>('.pager-total')!;
  const previous = controls.querySelector<HTMLButtonElement>('[data-page-step="-1"]')!;
  const next = controls.querySelector<HTMLButtonElement>('[data-page-step="1"]')!;
  let items: string[] = [];
  let capacity = 1;
  let page = 0;
  let available = 0;
  let pagingAllowed = false;
  let showPager = false;
  let pagerTransition: Animation | undefined;
  const pagerHeight = 54;
  const rowMinimum = 132;
  let markup = '';
  let outgoing: HTMLElement | undefined;
  const count = () => Math.max(1, Math.ceil(items.length / capacity));
  const timing = { duration: 280, easing: 'cubic-bezier(.22,1,.36,1)' };

  function setPagerVisible(visible: boolean) {
    if (visible === showPager) return;
    const opacity = controls.hidden ? 0 : Number(getComputedStyle(controls).opacity);
    pagerTransition?.cancel();
    showPager = visible;
    controls.inert = !visible;
    controls.classList.toggle('pager-leaving', !visible);
    if (reduce.matches) {
      controls.hidden = !visible;
      return;
    }
    controls.hidden = false;
    pagerTransition = controls.animate([{ opacity }, { opacity: visible ? 1 : 0 }], {
      duration: 260, easing: 'ease-in-out',
    });
    pagerTransition.onfinish = () => { controls.hidden = !showPager; };
  }

  function render(direction = 0, reveal = false) {
    const pages = count();
    page = Math.max(0, Math.min(page, pages - 1));
    setPagerVisible(pagingAllowed && pages > 1);
    input.max = String(pages);
    input.value = String(page + 1);
    total.textContent = `/ ${pages}`;
    previous.disabled = page === 0;
    next.disabled = page + 1 === pages;
    const nextMarkup = items.slice(page * capacity, (page + 1) * capacity).join('');
    if (markup === nextMarkup) return;
    outgoing?.remove();
    grid.getAnimations().forEach(animation => animation.cancel());
    if (direction && !reduce.matches && grid.childElementCount) {
      const previousGrid = grid.cloneNode(true) as HTMLElement;
      outgoing = previousGrid;
      previousGrid.classList.add('home-grid-outgoing');
      previousGrid.inert = true;
      previousGrid.setAttribute('aria-hidden', 'true');
      viewport.append(previousGrid);
      previousGrid.animate([
        { transform: 'translateX(0)', opacity: 1 },
        { transform: `translateX(${-100 * direction}%)`, opacity: .3 },
      ], timing).onfinish = () => previousGrid.remove();
    }
    grid.innerHTML = nextMarkup;
    markup = nextMarkup;
    if (direction && !reduce.matches) grid.animate([
      { transform: `translateX(${100 * direction}%)`, opacity: .3 },
      { transform: 'translateX(0)', opacity: 1 },
    ], timing);
    else if (reveal && !reduce.matches) grid.animate([{ opacity: .5 }, { opacity: 1 }], timing);
  }

  function resize(height: number, allowPaging: boolean, reveal = false) {
    available = height;
    pagingAllowed = allowPaging;
    const style = getComputedStyle(grid);
    const columns = style.gridTemplateColumns.trim().split(/\s+/).filter(Boolean).length || 1;
    const gap = parseFloat(style.rowGap) || 0;
    const previewLimit = parseInt(style.getPropertyValue('--home-preview-max-rows'), 10) || 5;
    const limit = allowPaging ? 5 : previewLimit;
    const rows = (space: number) => Math.max(1, Math.min(limit, Math.floor((space + gap) / (rowMinimum + gap))));
    const needsPager = allowPaging && items.length > columns * rows(height);
    const gridHeight = Math.max(rowMinimum, height - (needsPager ? pagerHeight : 0));
    const rowCount = rows(gridHeight);
    const nextCapacity = columns * rowCount;
    if (capacity !== nextCapacity) {
      page = Math.floor(page * capacity / nextCapacity);
      capacity = nextCapacity;
    }
    if (!allowPaging) page = 0;
    const occupied = Math.min(rowCount, Math.ceil(items.length / columns));
    const rowHeight = occupied === rowCount ? (gridHeight - gap * (rowCount - 1)) / rowCount : rowMinimum;
    grid.style.setProperty('--home-row-size', rowHeight + 'px');
    render(0, reveal);
  }
  function goTo(index: number) {
    const target = Math.max(0, Math.min(index, count() - 1));
    const direction = Math.sign(target - page);
    page = target;
    render(direction);
  }
  previous.onclick = () => goTo(page - 1);
  next.onclick = () => goTo(page + 1);
  onSwipe(viewport, (x, y) => {
    if (pagingAllowed && Math.abs(x) > Math.abs(y) * 1.3) goTo(page - Math.sign(x));
  });
  controls.addEventListener('submit', event => {
    event.preventDefault();
    if (Number.isInteger(input.valueAsNumber)) goTo(input.valueAsNumber - 1);
  });
  input.addEventListener('blur', () => { input.value = String(page + 1); });

  return {
    resize,
    setGames(nextGames: LibraryGame[], reset: boolean, animate: boolean) {
      items = nextGames.map(gameTile);
      if (reset) page = 0;
      resize(available, pagingAllowed, reset && animate);
      return items.length;
    },
  };
}
