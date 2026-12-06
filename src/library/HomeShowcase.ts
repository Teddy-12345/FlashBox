// 首页透视轮播，滚轮步进并缓动吸附到中心。
import { placeholder } from './model';
import { onSwipe } from '../shared/swipe';
import './HomeShowcase.css';

export function mountShowcase(host: HTMLElement) {
  const slides = Array.from({ length: 7 }, (_, index) => index);
  let current = 0;
  let wheelTotal = 0;
  let lastWheel = -Infinity;
  let wheelGesture = -Infinity;
  host.innerHTML = `<div class="showcase-stage">${slides.map(index =>
    `<button type="button" class="showcase-slide" data-slide="${index}" aria-label="施工中"><img src="${placeholder}" alt="" draggable="false"></button>`,
   ).join('')}</div><div class="showcase-position" role="group" aria-label="轮播位置">${slides.map((_, index) => `<button type="button" aria-label="第 ${index + 1} 张"><span></span></button>`).join('')}</div>`;
  const buttons = Array.from(host.querySelectorAll<HTMLButtonElement>('[data-slide]'));
  const position = host.querySelector<HTMLElement>('.showcase-position')!;
  const markers = position.querySelectorAll('button');
  const render = () => {
    buttons.forEach((button, index) => {
      const half = Math.floor(slides.length / 2);
      const offset = (index - current + half + slides.length) % slides.length - half;
      button.dataset.offset = String(offset);
      button.tabIndex = offset === 0 ? 0 : -1;
      button.setAttribute('aria-hidden', String(Math.abs(offset) > 2));
      if (offset === 0) markers[index].setAttribute('aria-current', 'true');
      else markers[index].removeAttribute('aria-current');
    });
  };
  const goTo = (index: number) => {
    const next = (index + slides.length) % slides.length;
    if (current === next) return;
    buttons.forEach(button => button.classList.remove('is-leaving-center'));
    buttons[current].classList.add('is-leaving-center');
    current = next;
    render();
  };
  const step = (direction: number) => goTo(current + direction);
  onSwipe(host, (x, y) => { if (Math.abs(x) > Math.abs(y) * 1.3) step(-Math.sign(x)); });
  markers.forEach((marker, index) => marker.addEventListener('click', () => goTo(index)));
  const scroll = (event: WheelEvent) => {
    if (event.ctrlKey) return;
    event.preventDefault();
    const delta = Math.abs(event.deltaX) > Math.abs(event.deltaY) ? event.deltaX : event.deltaY;
    const now = performance.now();
    if (now - wheelGesture > 180) wheelTotal = 0;
    wheelGesture = now;
    if (now - lastWheel < 320) return;
    wheelTotal += delta * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? 100 : 1);
    if (Math.abs(wheelTotal) >= 40) {
      step(Math.sign(wheelTotal));
      wheelTotal = 0;
      lastWheel = now;
    }
  };
  host.addEventListener('click', event => {
    const button = (event.target as Element).closest<HTMLButtonElement>('[data-slide]');
    if (!button) return;

    // 透视层重叠时，用中心卡片边界判断点击方向。
    const bounds = host.getBoundingClientRect();
    const center = buttons[current];
    const distance = event.clientX - (bounds.left + bounds.width / 2);
    const outsideCenter = event.detail > 0 && Math.abs(distance) > center.offsetWidth / 2;
    const offset = Number(button.dataset.offset);
    if (offset !== 0) goTo(Number(button.dataset.slide));
    else if (outsideCenter) step(Math.sign(distance));
  });
  host.addEventListener('keydown', event => {
    if (position.contains(event.target as Node)) return;
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
    event.preventDefault();
    step(event.key === 'ArrowRight' ? 1 : -1);
    buttons[current].focus({ preventScroll: true });
  });
  render();
  return scroll;
}

