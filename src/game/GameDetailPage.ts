// 游戏详情使用媒体舞台、共享游戏操作与可扫描的键位卡片。
import type { GameControl, LibraryGame, VariantKind } from '../api/contracts';
import { icon, iconButton } from '../shared/icon';
import { escapeHtml as escape } from '../shared/escapeHtml';
import { placeholder } from '../library/model';
import './GameDetailPage.css';

export const variants: Record<VariantKind, string> = {
  original: '原版', invincible: '无敌版', modified: '修改版', completed: '通关版', other: '其他版本',
};

function controlsMarkup(controls: GameControl[]): string {
  const groups = new Map<string, string[]>();
  for (const { input, action } of controls) {
    if (/鼠标|mouse|左键|右键|中键|滚轮|点击|拖动/i.test(input)) continue;
    const direction = /方向键|上下左右|←|→|↑|↓|Arrow|W[\s、,+\/]*A[\s、,+\/]*S[\s、,+\/]*D/i.test(input);
    const keys = direction ? ['W', 'A', 'S', 'D']
      : /跳跃|跳起|Jump/i.test(action) || /空格|Space/i.test(input) ? ['Space']
      : input.split(/\s*[、，,／/＋+或]\s*/).map(key => key.trim()).filter(Boolean);
    if (keys.length) groups.set(direction ? '移动' : action || '操作', keys);
  }
  if (!groups.size) return '';
  return `<section class="detail-controls" aria-label="操作方式"><h2>操作方式</h2>
    <div class="control-chips">${[...groups].map(([label, keys]) =>
      `<div class="control-chip"><span class="control-keys">${keys.map(key => `<kbd>${escape(key)}</kbd>`).join('')}</span><span>${escape(label)}</span></div>`).join('')}</div>
  </section>`;
}

function screenshotGallery(images: string[], title: string): string {
  return `<section class="game-media-slot${images.length ? '' : ' is-placeholder'}" aria-label="游戏截图">
    <img class="detail-screenshot" src="${escape(images[0] || placeholder)}" alt="${images.length ? escape(title) + '游戏截图' : ''}" draggable="false">
    ${images.length > 1 ? `<div class="detail-gallery-dots" role="group" aria-label="选择截图">
      ${images.map((_, index) => `<button type="button" data-screenshot="${index}" aria-pressed="${index === 0}" aria-label="截图 ${index + 1}"><span></span></button>`).join('')}
    </div>` : ''}
  </section>`;
}

export function gameDetailPage(game: LibraryGame): string {
  const images = game.screenshotUrls;
  const variant = game.variant.label || (game.variant.kind !== 'original' ? variants[game.variant.kind] : '');
  return `<div class="game-detail-page">
    <div class="detail-toolbar" role="group" aria-label="游戏操作">
      ${iconButton('arrow_left', '返回游戏库', 'detail-back')}
      ${iconButton(game.favorite ? 'star_filled' : 'star', game.favorite ? '取消收藏' : '收藏游戏', 'favorite-game', `aria-pressed="${game.favorite}"`)}
      ${game.installed
        ? iconButton('trash', '卸载游戏', 'uninstall-game', 'data-delete-action="true"')
        : ''}
      ${!game.playable && game.namespace === 'offical' ? iconButton('download', '下载游戏', 'install-game') : ''}
      ${game.namespace === 'user' ? iconButton('settings', '编辑游戏', 'edit-game') : ''}
    </div>
    <article class="game-detail-layout" aria-label="游戏详情">
      ${screenshotGallery(images, game.title)}
      <section class="game-info-column" aria-label="游戏信息">
        <div class="game-heading"><img src="${escape(game.logoUrl || placeholder)}" alt=""><div>
          ${game.genre || variant ? `<p class="game-classification">${[game.genre, variant].filter(Boolean).map(escape).join(' · ')}</p>` : ''}
          <h1>${escape(game.title)}</h1>
        </div></div>
        <div class="detail-summary">
        ${game.description ? `<p class="game-description">${escape(game.description)}</p>` : ''}
        ${controlsMarkup(game.controls)}
        </div>
        <div class="detail-launch">
        <button type="button" class="ui-button ui-button--primary detail-primary" data-action="${game.playable ? 'launch' : 'install-game'}" ${game.playable || game.namespace === 'offical' ? '' : 'disabled'}>
          ${icon(game.playable ? 'play' : 'download')}${game.playable ? '启动游戏' : '下载游戏'}
        </button>
        <p class="game-operation-status" role="status"></p>
        </div>
      </section>
    </article>
  </div>`;
}
