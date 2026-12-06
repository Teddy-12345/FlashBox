// 应用组合入口；游戏库与功能弹窗由所属模块维护。
import { mountLibrary } from '../library/view';
export function mountApp(root: HTMLElement): void {
  mountLibrary(root);
}
