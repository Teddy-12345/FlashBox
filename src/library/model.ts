// 浏览器预览只展示随应用提供的实验目录，桌面游戏由 SQLite 返回。
import type { GameMetadata, LibraryGame } from '../api/contracts';
interface Manifest extends GameMetadata { id: string; logo: string | null; screenshots: string[] }
const manifests = import.meta.glob<Manifest>('../../assets/runtime/game-library/*/game.json', {
  eager: true, import: 'default',
});
export const bundledGames: LibraryGame[] = Object.values(manifests).map(game => {
  const path = `/game-library/${game.id}/`;
  return { ...game, namespace: 'offical', installed: true, playable: true, favorite: false, lastPlayedAt: null,
    logoUrl: game.logo ? path + game.logo : null,
    screenshotUrls: game.screenshots.map(file => path + file) };
});
export const placeholder = '/media/placeholders/under-construction.svg';
