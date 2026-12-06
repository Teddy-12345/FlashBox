// 原生 DOM 功能页共享的外层结构；顶栏由 React 承载上游动画组件。
export function appShell(): string {
  return '<div id="navigation-host"></div><section class="page-content" aria-label="游戏库"></section>';
}
