// 前端启动入口，仅组合应用和基础样式。
import { mountApp } from './app/bootstrap';
import './styles/base.css';
import './shared/components/library.css';
import './shared/components/DeleteAction.css';
import './styles/components.css';
const root = document.querySelector<HTMLElement>('#app');
if (!root) throw new Error('缺少应用挂载节点');
mountApp(root);
import './styles/brand.css';
import './styles/android.css';
