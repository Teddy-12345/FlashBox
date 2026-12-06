// 首页、收藏和本地游戏共用真实游戏图标网格。
import { icon } from '../shared/icon';
import { escapeHtml } from '../shared/escapeHtml';
import type { LibraryGame } from '../api/contracts';
import { placeholder } from './model';

export function gameTile(game: LibraryGame): string {
  return `
    <div class="game-item" role="listitem">
      <button type="button" class="game-icon" data-game="${escapeHtml(game.id)}" aria-label="${escapeHtml(game.title)}">
        <img class="game-placeholder" src="${escapeHtml(game.logoUrl || placeholder)}" alt="" draggable="false">
        ${game.favorite ? `<span class="favorite-badge">${icon('star_filled')}</span>` : ''}
      </button>
      <span class="game-tile-name">${escapeHtml(game.title)}</span>
    </div>`;
}

export function gameGrid(games: LibraryGame[], page: string): string {
  if (!games.length) return `<div class="symbol-state">${icon(page === 'favorites' ? 'star' : 'search')}</div>`;
  return `<div class="game-grid" role="list">${games.map(gameTile).join('')}</div>`;
}
