// 设置确认框统一处理取消、提交和失败反馈。
import { useEffect, useRef } from 'react';
import { icon } from '../shared/icon';

export type Prompt = {
  title: string;
  message: string;
  error?: string;
  checkbox?: string;
  danger?: boolean;
  action?: (checked: boolean) => Promise<void>;
};
export type Confirm = (prompt: Prompt) => void;
export type Run = (operation: () => Promise<void>, error: string) => void;

export function SettingIcon({ name }: { name: string }) {
  return <span className="setting-icon" dangerouslySetInnerHTML={{ __html: icon(name) }} />;
}

export function SettingsDialog({ prompt, busy, close, submit }: {
  prompt: Prompt;
  busy: boolean;
  close: () => void;
  submit: (checked: boolean) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const checkbox = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const node = dialog.current;
    node?.showModal();
    return () => { node?.close(); };
  }, []);
  return <dialog ref={dialog} className="settings-dialog" aria-labelledby="settings-dialog-title"
    onCancel={event => { event.preventDefault(); if (!busy) close(); }}>
    <h2 id="settings-dialog-title">{prompt.title}</h2>
    <p>{prompt.message}</p>
    {prompt.checkbox && <label className="settings-dialog-option"><input ref={checkbox} type="checkbox" disabled={busy} />{prompt.checkbox}</label>}
    <div className="settings-panel-actions">
      {prompt.action && <button autoFocus className="ui-button" disabled={busy} onClick={close}>取消</button>}
      <button className={prompt.danger ? "ui-button delete-action" : "ui-button ui-button--primary"} disabled={busy} onClick={() => prompt.action ? submit(checkbox.current?.checked ?? false) : close()}>确认</button>
    </div>
  </dialog>;
}
