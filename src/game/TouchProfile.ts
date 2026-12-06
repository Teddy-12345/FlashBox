// 根据游戏清单和已知样本选择触控布局，调整结果按游戏保存。
import type { LibraryGame } from '../api/contracts';

export function touchProfile(game: LibraryGame) {
  const keys = ['ArrowUp', 'ArrowLeft', 'ArrowDown', 'ArrowRight', 'Space', 'KeyJ', 'KeyE'];
  const profile = { mode: 'tap', keys, positions: [] as number[][], size: 56 };
  if (/死神\s*vs\s*火影/i.test(game.title)) {
    profile.mode = 'keys';
    keys.splice(0, keys.length, 'KeyW', 'KeyA', 'KeyS', 'KeyD', 'KeyK', 'KeyJ', 'KeyL', 'KeyU', 'KeyI', 'KeyO');
  } else if (/入侵者\s*2/.test(game.title)) {
    profile.mode = 'aim';
    keys.splice(0, 4, 'KeyW', 'KeyA', 'KeyS', 'KeyD');
  } else if (/最后的忍者/.test(game.title)) {
    profile.mode = 'keys';
  } else {
    for (const { input, action } of game.controls) {
      if (/^(W[\s、,+/]*A[\s、,+/]*S[\s、,+/]*D)$/i.test(input.trim())) {
        keys.splice(0, 4, 'KeyW', 'KeyA', 'KeyS', 'KeyD');
        profile.mode = 'keys';
      }
      if (/方向键|上下左右/.test(input)) profile.mode = 'keys';
      const code = /^[a-z]$/i.test(input.trim()) ? 'Key' + input.trim().toUpperCase()
        : /^(space|空格)$/i.test(input.trim()) ? 'Space' : '';
      if (!code) continue;
      profile.mode = 'keys';
      if (/跳|jump/i.test(action)) keys[4] = code;
      else if (/攻|射|attack/i.test(action)) keys[5] = code;
      else if (/交互|互动|use/i.test(action)) keys[6] = code;
      else if (!keys.includes(code) && keys.length < 13) keys.push(code);
    }
  }
  const storageKey = 'flashbox-touch:' + game.id;
  return {
    load() {
      try { return JSON.parse(localStorage.getItem(storageKey) ?? 'null') ?? profile; }
      catch { return profile; }
    },
    save(value: unknown) {
      try { localStorage.setItem(storageKey, JSON.stringify(value)); } catch { /* 存储不可用时保留当前布局。 */ }
    },
  };
}
