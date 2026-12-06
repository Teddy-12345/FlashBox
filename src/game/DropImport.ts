// 主窗口拖入反馈由原生事件驱动，不向前端暴露文件路径。
import { backend, isDesktop } from '../api/backend';

export function mountDropImport(root: HTMLElement, refresh: () => Promise<void>) {
  if (!isDesktop()) return;
  const overlay = document.createElement('div');
  overlay.className = 'drop-import-overlay';
  overlay.hidden = true;
  overlay.setAttribute('aria-hidden', 'true');
  overlay.innerHTML = '<div class="drop-import-target"><strong>将 SWF 或 ZIP 文件拖到这里</strong><span>松开后加入本地游戏库</span></div>';
  const result = document.createElement('div');
  result.className = 'drop-import-result';
  result.setAttribute('role', 'status');
  result.hidden = true;
  root.append(overlay, result);
  const transitions = new WeakMap<HTMLElement, Animation>();
  function fade(element: HTMLElement, visible: boolean) {
    if (!visible && element.hidden) return;
    const opacity = element.hidden ? 0 : Number(getComputedStyle(element).opacity);
    transitions.get(element)?.cancel();
    element.hidden = false;
    const duration = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 220;
    const animation = element.animate([{ opacity }, { opacity: visible ? 1 : 0 }], { duration, easing: 'ease-in-out' });
    transitions.set(element, animation);
    animation.onfinish = () => { element.hidden = !visible; };
  }
  let dismiss: number | undefined;

  function show(message: string, error: boolean) {
    window.clearTimeout(dismiss);
    result.textContent = message;
    result.dataset.error = String(error);
    fade(result, true);
    dismiss = window.setTimeout(() => { fade(result, false); }, error ? 10000 : 4000);
  }

  void backend.onImportHover(visible => fade(overlay, visible)).catch(console.error);
  void backend.onImportResult(({ added, errors }) => {
    const summary = added ? `已导入 ${added} 个游戏` : '';
    show(errors.length || !added ? '请选择有效文件' : summary, errors.length > 0 || !added);
    if (added) void refresh().catch(() => show('游戏已入库，刷新列表失败', true));
  }).catch(console.error);
}
