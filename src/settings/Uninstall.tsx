// 所有页面使用同一套卸载确认、存档选项和实际删除命令。
import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { backend, describeError } from '../api/backend';
import type { LibraryGame } from '../api/contracts';
import { SettingsDialog, type Prompt } from './SettingsActions';

export function uninstallPrompt(game: LibraryGame, changed: () => Promise<void>): Prompt {
  return {
    title: '卸载游戏',
    message: '将移除本地的《' + game.title + '》。你可以保留它的存档。',
    checkbox: '同时删除本地存档',
    error: '卸载失败',
    danger: true,
    action: async deleteSaves => {
      await backend.uninstallGame(game.id, deleteSaves);
      await changed();
    },
  };
}

function PromptView({ initial, close }: { initial: Prompt; close: () => void }) {
  const [prompt, setPrompt] = useState(initial);
  const [busy, setBusy] = useState(false);
  return <SettingsDialog prompt={prompt} busy={busy} close={close} submit={checked => {
    if (!prompt.action || busy) return;
    setBusy(true);
    void prompt.action(checked).then(close).catch(reason => {
      setPrompt({ title: prompt.error ?? '操作失败', message: describeError(reason) });
      setBusy(false);
    });
  }} />;
}

export function showUninstall(game: LibraryGame, changed: () => Promise<void>) {
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  root.render(<PromptView initial={uninstallPrompt(game, changed)} close={() => {
    root.unmount();
    host.remove();
  }} />);
}
