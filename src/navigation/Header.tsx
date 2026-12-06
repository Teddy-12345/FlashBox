// 复用 WebTV 顶栏比例、RubberSegment 源码及原动效参数；仅适配 FlashBox 页面与搜索入口。
import { useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { flushSync } from 'react-dom';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import RubberSegment from '../shared/animation/RubberSegment';
import { icon } from '../shared/icon';
import { windowAction } from '../api/backend';
import './WebTVChrome.css';
import './Header.css';

function Icon({ name }: { name: string }) {
  return <span className="header-icon" dangerouslySetInnerHTML={{ __html: icon(name) }} />;
}
// 按 FlashBox 摇杆图标的外轮廓描线，和原图共用画布。
const logoOutline = 'M 543 99 C 604 99 650 146 652 208 C 678 206 699 213 724 226 L 986 380 C 1026 402 1049 449 1049 500 L 1049 855 C 1049 904 1026 939 983 962 L 690 1131 C 645 1155 602 1155 558 1132 L 280 971 C 227 942 199 906 199 851 L 199 511 C 199 453 222 407 267 378 L 447 277 C 431 256 424 232 428 206 C 433 149 480 99 543 99 Z';
const isTitleSpace = (target: EventTarget) =>
  target instanceof Element && !target.closest('button,input,label,.rubber-segment,.header-search,a,select,textarea');
interface HeaderState {
  page: string;
  title?: string;
  ready?: boolean;
  paused?: boolean;
  query?: string;
}
interface HeaderProps extends HeaderState { onNavigate: (page: string) => void; onSearch: (query: string) => void; onBeforeClose: () => Promise<void> }
function HeaderSearch({ value, onSearch }: { value: string; onSearch: (query: string) => void }) {
  const [searchOpen, setSearchOpen] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const composing = useRef(false);
  const [draft, setDraft] = useState(value);
  useEffect(() => { if (!composing.current) setDraft(value); }, [value]);
  const reduce = useReducedMotion();
  useEffect(() => { if (searchOpen) input.current?.focus(); }, [searchOpen]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setSearchOpen(true);
        input.current?.focus();
      }
      if (event.key === 'Escape' && !event.isComposing && !composing.current) setSearchOpen(false);
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, []);
  return <div className={`header-search${searchOpen ? ' is-open' : ''}`}>
        <motion.button className="header-search-trigger" aria-label="搜索" aria-expanded={searchOpen} aria-controls="header-search-input" onClick={() => setSearchOpen(open => !open)}><Icon name="search" /></motion.button>
        <motion.div className="header-search-reveal" initial={false} animate={{ width: searchOpen ? 152 : 0, opacity: searchOpen ? 1 : 0 }} transition={reduce ? { duration: 0 } : { type: 'spring', duration: .34, bounce: 0 }} inert={!searchOpen}>
          <input ref={input} id="header-search-input" type="search" aria-label="搜索游戏" value={draft}
            onCompositionStart={() => { composing.current = true; }}
            onCompositionEnd={event => { composing.current = false; setDraft(event.currentTarget.value); onSearch(event.currentTarget.value); }}
            onChange={event => {
              setDraft(event.currentTarget.value);
              if (!composing.current && !(event.nativeEvent as InputEvent).isComposing) onSearch(event.currentTarget.value);
            }} tabIndex={searchOpen ? 0 : -1} />
        </motion.div>
      </div>;
}
function Header({ page, title, ready, paused, query = '', onNavigate, onSearch, onBeforeClose }: HeaderProps) {
  const [logoPulse, setLogoPulse] = useState(0);
  const dragOrigin = useRef<{ x: number; y: number; started: boolean } | null>(null);
  useEffect(() => {
    const clear = () => { dragOrigin.current = null; };
    window.addEventListener('pointerup', clear);
    window.addEventListener('blur', clear);
    return () => {
      window.removeEventListener('pointerup', clear);
      window.removeEventListener('blur', clear);
    };
  }, []);
  const reduce = useReducedMotion();
  const spring = { type: 'spring' as const, stiffness: 470, damping: 30, mass: .65 };
  return <header className="app-chrome" onContextMenu={event => event.preventDefault()} onPointerDown={event => {
    dragOrigin.current = event.button === 0 && isTitleSpace(event.target)
      ? { x: event.clientX, y: event.clientY, started: false }
      : null;
  }} onPointerMove={event => {
    const origin = dragOrigin.current;
    if (!origin || origin.started || event.buttons !== 1) return;
    if (Math.hypot(event.clientX - origin.x, event.clientY - origin.y) < 4) return;
    origin.started = true;
    void windowAction('drag', {
      anchor: Math.max(.04, Math.min(.96, origin.x / window.innerWidth)),
      top: origin.y,
      held: () => dragOrigin.current === origin,
    }).catch(console.error);
  }} onPointerUp={() => { dragOrigin.current = null; }}
    onPointerCancel={() => { dragOrigin.current = null; }}
    onDoubleClick={event => {
    if (isTitleSpace(event.target)) void windowAction('maximize').catch(console.error);
  }}>
    <div className="header-controls">
      <motion.button className="chrome-home" aria-label="游戏库" whileHover={{ scale: 1.035 }} whileTap={{ scale: .97 }} transition={{ type: 'spring', stiffness: 460, damping: 30 }} onClick={() => { setLogoPulse(value => value + 1); onNavigate('home'); }}>
        <img src="/branding/flashbox.png" alt="" draggable={false} />
        {logoPulse > 0 && !reduce && (
          <svg key={logoPulse} className="flashbox-logo-trace" viewBox="0 0 1280 1280" aria-hidden="true">
            <path d={logoOutline} pathLength={1} fill="none" stroke="currentColor"
              strokeWidth="58" strokeLinecap="round" strokeLinejoin="round"
              strokeDasharray=".18 .82" />
          </svg>
        )}
      </motion.button>
      <AnimatePresence mode="wait" initial={false}>
      {page === 'player' ? (
        <motion.div key="playback" className="header-playback" initial={{opacity:0,y:reduce ? 0 : 4}} animate={{opacity:1,y:0}} exit={{opacity:0}} transition={{duration:reduce ? 0 : .16}} role="group" aria-label="游戏控制">
          <button type="button" data-action="back" aria-label="返回详情"><Icon name="arrow_left" /></button>
          <button type="button" data-action="player-pause" aria-label={paused ? '继续游戏' : '暂停游戏'} aria-pressed={Boolean(paused)} disabled={!ready}>
            <Icon name={paused ? 'play' : 'pause'} />
          </button>
          <button type="button" data-action="player-fullscreen" aria-label="游戏全屏">
            <Icon name="fullscreen" />
          </button>
        </motion.div>
      ) : <motion.nav key="sections" aria-label="功能页面" initial={{opacity:0,y:reduce ? 0 : 4}} animate={{opacity:1,y:0}} exit={{opacity:0}} transition={{duration:reduce ? 0 : .16}}><RubberSegment navigation size="lg" inset={0} className="chrome-segments" value={page}
        items={[
          { value: 'settings', icon: <Icon name="settings" />, label: <span className="sr-only">设置</span> },
          { value: 'favorites', icon: <Icon name="star" />, label: <span className="sr-only">收藏</span> },
          { value: 'local', icon: <Icon name="folder" />, label: <span className="sr-only">本地</span> },
        ]} onChange={onNavigate} trackColor="rgb(var(--c-chip) / .75)" thumbColor="rgb(var(--c-nav-thumb))"
        textColor="rgb(var(--c-muted))" activeTextColor="rgb(var(--c-content))" stretch={8} squash={0} speed={.85} glide={12} />
      </motion.nav>}
      </AnimatePresence>
      {title && <span className="header-game-title">{title}</span>}
      <AnimatePresence initial={false}>
        {page === 'home' && <motion.div key="search" className="header-search-slot"
          initial={{opacity:0,scale:reduce ? 1 : .88}} animate={{opacity:1,scale:1}}
          exit={{opacity:0,scale:reduce ? 1 : .88}} transition={{duration:reduce ? 0 : .18}}>
          <HeaderSearch value={query} onSearch={onSearch} />
        </motion.div>}
      </AnimatePresence>
      <div className="header-drag-space" />
    </div>
    <div className="window-controls">
      {([['minimize','最小化'],['maximize','最大化或还原'],['close','关闭窗口']] as const).map(([action, label]) => <motion.button key={action} className={`window-${action}`} aria-label={label} title={label} initial="rest" animate="rest" whileHover="hover" whileTap="press" onClick={() => void (action === 'close' ? onBeforeClose().then(() => windowAction(action)) : windowAction(action)).catch(console.error)}><motion.span className="window-dot" variants={{ rest: { scale: 1 }, hover: { scale: reduce ? 1 : 1.08 }, press: { scale: reduce ? 1 : .96 } }} transition={spring}><Icon name={action === 'maximize' ? 'window_maximize' : action === 'minimize' ? 'window_minimize' : 'close'} /></motion.span></motion.button>)}
    </div>
  </header>;
}
export function mountHeader(host: HTMLElement, page: string, onNavigate: (page: string) => void, onSearch: (query: string) => void, onBeforeClose: () => Promise<void>) {
  const root = createRoot(host);
  const update = (state: HeaderState) => flushSync(() => root.render(<Header {...state} onNavigate={onNavigate} onSearch={onSearch} onBeforeClose={onBeforeClose} />));
  update({ page });
  return { update };
}




