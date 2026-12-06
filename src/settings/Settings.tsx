// 设置页保留 WebTV 的分类导航和过渡，功能按 FlashBox 的本地数据组织。
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { AnimatePresence, motion, useReducedMotion } from 'motion/react';
import { AboutPanel } from './AboutPanel';
import { ShortcutRecorder } from './ShortcutRecorder';
import { TouchSwitch } from './TouchSwitch';
import { backend, describeError, isDesktop } from '../api/backend';
import type { AppRelease, Locations, Settings as Preferences, Theme } from '../api/contracts';
import { placeholder } from '../library/model';
import { version } from '../../package.json';
import { GameManagement } from './GameManagement';
import { StoragePanel } from './StoragePanel';
import { SettingIcon as Icon, SettingsDialog, type Prompt, type Run } from './SettingsActions';
import './WebTVSettings.css';
import './Settings.css';

const settingsCategories = [
  ['general', '通用', 'settings'],
  ['controls', '控制', 'keyboard'],
  ['storage', '存储', 'folder'],
  ['data', '数据', 'analytics'],
  ['developer', '开发', 'code'],
  ['about', '关于', 'info'],
] as const;
const categories = /Android/i.test(navigator.userAgent)
  ? settingsCategories.filter(([id]) => id !== 'developer')
  : settingsCategories;
type Category = (typeof settingsCategories)[number][0];
let selectedCategory: Category = 'general';
export const defaultSettings: Preferences = { theme: 'system', pauseInBackground: true, bossKey: 'F11', fullscreenKey: 'F12', pauseKey: 'F10' };

function Row({ label, children }: { label: string; children: ReactNode }) {
  return <div className="st-setting-row">
    <span className="st-row-title">{label}</span>
    <div className="st-setting-row-control">{children}</div>
  </div>;
}

interface Props {
  initial: Preferences;
  onPreferences: (settings: Preferences) => void;
  onLibraryChange: () => Promise<void>;
}
function Settings({ initial, onPreferences, onLibraryChange }: Props) {
  const [tab, setTab] = useState<Category>(selectedCategory);
  const [preferences, setPreferences] = useState(initial);
  const [paths, setPaths] = useState<Locations | null>(null);
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const [busy, setBusy] = useState(false);
  const [update, setUpdate] = useState<AppRelease | null | undefined>();
  const operation = useRef(false);
  const reduce = useReducedMotion();
  const desktop = isDesktop();

  const execute = async (action: () => Promise<void>, error: string, dismiss = false) => {
    if (operation.current) return;
    operation.current = true;
    setBusy(true);
    try {
      await action();
      if (dismiss) setPrompt(null);
    } catch (reason) {
      setPrompt({ title: error, message: describeError(reason) });
    } finally {
      operation.current = false;
      setBusy(false);
    }
  };
  const run: Run = (action, error) => { void execute(action, error); };
  const applyPreferences = (next: Preferences) => { setPreferences(next); onPreferences(next); };
  const changePreferences = (next: Partial<Preferences>) => execute(async () => {
    const value = { ...preferences, ...next };
    applyPreferences(desktop ? await backend.updateSettings(value) : value);
  }, '修改设置失败');
  useEffect(() => {
    if (desktop) void backend.getLocations().then(setPaths).catch(reason =>
      setPrompt({ title: '读取地址失败', message: describeError(reason) }));
  }, [desktop]);
  const changeTab = (next: Category) => {
    selectedCategory = next;
    setTab(next);
  };
  const reset = (factory: boolean) => setPrompt({
    title: factory ? '恢复出厂设置' : '恢复默认设置',
    message: factory
      ? '所有游戏、存档、收藏和设置都会被删除，无法恢复。'
      : '将恢复默认设置，并把游戏、存档与收藏移回默认目录。',
    error: factory ? '恢复出厂设置失败' : '恢复默认设置失败',
    action: async () => {
      if (factory) {
        await backend.factoryReset();
        applyPreferences(defaultSettings);
        setPaths(await backend.getLocations());
        await onLibraryChange();
      } else {
        setPaths(await backend.resetSettings());
        applyPreferences(defaultSettings);
      }
    },
  });
  const platform = /Android/i.test(navigator.userAgent) ? 'Android'
    : /Windows/i.test(navigator.userAgent) ? 'Windows'
    : /Mac/i.test(navigator.userAgent) ? 'macOS' : 'Linux';
  return (
    <section className="st-settings-page" aria-label="设置页面">
      <div className="st-settings-shell">
        <aside className="st-settings-sidebar">
          <div
            className="st-settings-categories"
            role="tablist"
            aria-label="设置分类"
            aria-orientation="vertical"
          >
            {categories.map(([id, label, name], index) => (
              <button
                key={id}
                id={`settings-tab-${id}`}
                className="st-settings-category"
                role="tab"
                aria-selected={tab === id}
                aria-controls={`settings-panel-${id}`}
                tabIndex={tab === id ? 0 : -1}
                onClick={() => changeTab(id)}
                onKeyDown={(e) => {
                  let next = index;
                  if (e.key === "ArrowDown" || e.key === "ArrowRight")
                    next = (index + 1) % categories.length;
                  else if (e.key === "ArrowUp" || e.key === "ArrowLeft")
                    next = (index + categories.length - 1) % categories.length;
                  else if (e.key === "Home") next = 0;
                  else if (e.key === "End") next = categories.length - 1;
                  else return;
                  e.preventDefault();
                  changeTab(categories[next][0]);
                  document
                    .getElementById(`settings-tab-${categories[next][0]}`)
                    ?.focus();
                }}
              >
                {tab === id && (
                  <motion.span
                    className="st-active-rail"
                    layoutId="settings-active"
                    transition={{ type: "spring", stiffness: 460, damping: 36 }}
                  />
                )}
                <span className="st-category-icon">
                  <Icon name={name} />
                </span>
                <span className="st-category-copy">
                  <strong>{label}</strong>
                </span>
              </button>
            ))}
          </div>
        </aside>
        <div className="st-settings-workspace">
          <AnimatePresence mode="wait" initial={false}>
            <motion.div
              key={tab}
              className="st-settings-panel atelier-general"
              role="tabpanel"
              id={`settings-panel-${tab}`}
              aria-labelledby={`settings-tab-${tab}`}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{
                opacity: 0,
                y: -4,
                transition: { duration: reduce ? 0 : 0.1 },
              }}
              transition={{
                duration: reduce ? 0 : 0.22,
                ease: [0.22, 1, 0.36, 1],
              }}
            >
              {tab === 'general' && <>
                <Row label="主题">
                  <div className="setting-choice" role="group" aria-label="主题">
                    {([['light', 'sun', '浅色'], ['dark', 'moon', '深色'], ['system', 'monitor', '跟随系统']] as const)
                      .map(([theme, name, label]) => <button key={theme} type="button" className="st-icon-button"
                        aria-label={label} aria-pressed={preferences.theme === theme} disabled={busy}
                        onClick={() => changePreferences({ theme: theme as Theme })}><Icon name={name} /></button>)}
                  </div>
                </Row>
                <Row label="后台暂停">
                  <TouchSwitch value={preferences.pauseInBackground} disabled={busy} label="后台暂停"
                    onChange={pauseInBackground => changePreferences({ pauseInBackground })} />
                </Row>
              </>}
              {tab === 'controls' && platform === 'Android' ? <Row label="手机操控"><p>启动游戏后，打开「映射」调整按键、位置和大小。布局按游戏保存。</p></Row> : tab === 'controls' && ([['bossKey', '老板键'], ['fullscreenKey', '全屏'], ['pauseKey', '暂停游戏']] as const).map(([field, label]) => (
                <Row key={field} label={label}>
                  <ShortcutRecorder label={label} value={preferences[field]} disabled={busy}
                    onChange={key => changePreferences({ [field]: key })} />
                </Row>
              ))}
              {tab === 'storage' && <StoragePanel locations={paths} onChange={setPaths} confirm={setPrompt} run={run} />}
              {tab === 'data' && <GameManagement confirm={setPrompt} run={run} changed={onLibraryChange} />}
              {tab === 'developer' && <div className="settings-development" aria-label="施工中">
                <img src={placeholder} alt="施工中" />
              </div>}
              {tab === 'about' && <AboutPanel platform={platform} version={version}
                busy={!desktop || busy} reset={reset} update={update} checkUpdate={() => run(async () => {
                  setUpdate(undefined);
                  setUpdate(await backend.checkUpdate());
                }, '检查更新失败')} />}
            </motion.div>
          </AnimatePresence>
        </div>
      </div>
      {prompt && <SettingsDialog prompt={prompt} busy={busy} close={() => setPrompt(null)}
        submit={checked => { if (prompt.action) void execute(() => prompt.action!(checked), prompt.error ?? '操作失败', true); }} />}
    </section>
  );
}
export function mountSettings(host: HTMLElement, props: Props): () => void {
  const root = createRoot(host);
  root.render(<Settings {...props} />);
  return () => root.unmount();
}


