// 清理发行前端里的测试游戏，保留空目录清单供原生游戏库读取。
import { readdir, rm, writeFile } from 'node:fs/promises';

const catalog = new URL('../dist/game-library/', import.meta.url);
for (const entry of await readdir(catalog)) {
  if (entry !== 'catalog.json') {
    await rm(new URL(encodeURIComponent(entry), catalog), { recursive: true });
  }
}
await writeFile(new URL('catalog.json', catalog), '[]\n');
