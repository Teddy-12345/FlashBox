// 识别单指方向手势，避开系统边缘返回及文字输入。
export function onSwipe(element: HTMLElement, callback: (x: number, y: number, target: Element) => void) {
  let start: { x: number; y: number; id: number; target: Element } | undefined;
  element.addEventListener('touchstart', event => {
    start = undefined;
    const touch = event.touches[0];
    const target = event.target;
    if (event.touches.length !== 1 || !(target instanceof Element) ||
      target.closest('input,textarea,select') || touch.clientX < 24 || touch.clientX > innerWidth - 24) return;
    start = { x: touch.clientX, y: touch.clientY, id: touch.identifier, target };
  }, { passive: true });
  element.addEventListener('touchcancel', () => { start = undefined; });
  element.addEventListener('touchend', event => {
    const initial = start;
    start = undefined;
    const touch = Array.from(event.changedTouches).find(item => item.identifier === initial?.id);
    if (!initial || !touch) return;
    const x = touch.clientX - initial.x;
    const y = touch.clientY - initial.y;
    if (Math.max(Math.abs(x), Math.abs(y)) >= 42) callback(x, y, initial.target);
  }, { passive: true });
}
