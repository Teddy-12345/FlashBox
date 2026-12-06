// 玩家游戏资料编辑页。
import { backend, describeError } from '../api/backend';
import type { GameMetadata, LibraryGame, VariantKind } from '../api/contracts';
import { escapeHtml as escape } from '../shared/escapeHtml';
import { iconButton } from '../shared/icon';
import { variants } from './GameDetailPage';
import './LibraryEditor.css';

const back = () => iconButton('arrow_left', '返回', 'back');
function status(host: HTMLElement, message: string) {
  const output = host.querySelector<HTMLElement>('[role=status]');
  if (output) output.textContent = message;
}
function submit(form: HTMLFormElement, operation: () => Promise<void>) {
  form.addEventListener('submit', event => {
    event.preventDefault();
    const button = form.querySelector<HTMLButtonElement>('[type=submit]')!;
    if (button.disabled) return;
    button.disabled = true;
    status(form, '');
    void operation().catch(error => status(form, describeError(error))).finally(() => { button.disabled = false; });
  });
}
export function mountEditor(host: HTMLElement, game: LibraryGame, saved: () => Promise<void>) {
  const controls = game.controls.map(row => `${row.input} = ${row.action}`).join('\n');
  host.innerHTML = `<section class="library-editor">${back()}<h1>编辑游戏</h1><form>
    <label>游戏名<input name="title" value="${escape(game.title)}" maxlength="120" required></label>
    <label>游戏类型<input name="genre" value="${escape(game.genre)}" maxlength="60"></label>
    <label>游戏简介<textarea name="description" rows="3" maxlength="4000">${escape(game.description)}</textarea></label>
    <label>游戏键位<textarea name="controls" rows="3" placeholder="每行一项，例如 鼠标左键 = 选择">${escape(controls)}</textarea></label>
    <label>版本类型<select name="kind">${Object.entries(variants).map(([kind, label]) => `<option value="${kind}" ${kind === game.variant.kind ? 'selected' : ''}>${label}</option>`).join('')}</select></label>
    <label>版本名称<input name="label" value="${escape(game.variant.label)}" maxlength="120"></label>
    <label>游戏图标<input type="file" name="logo" accept="image/png,image/jpeg,image/webp"></label>
    <button class="ui-button ui-button--primary" type="submit">保存</button><p role="status"></p></form></section>`;
  const form = host.querySelector('form')!;
  submit(form, async () => {
    const data = new FormData(form);
    const field = (name: string) => String(data.get(name) ?? '').trim();
    const metadata: GameMetadata = {
      title: field('title'), genre: field('genre'), description: field('description'),
      controls: field('controls').split('\n').filter(line => line.trim()).map(line => {
        const split = line.indexOf('=');
        if (split < 1) throw new Error('每行键位使用“按键 = 动作”格式');
        return { input: line.slice(0, split).trim(), action: line.slice(split + 1).trim() };
      }),
      variant: { kind: field('kind') as VariantKind, label: field('label') },
    };
    const logo = data.get('logo');
    await backend.updateGameMetadata(game.id, metadata);
    if (logo instanceof File && logo.size) await backend.setGameLogo(game.id, logo);
    if (form.isConnected) await saved();
  });
}

