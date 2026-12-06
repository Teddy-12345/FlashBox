// 沿用 WebTV 的单键录入流程，录入期间释放 Windows 老板键。
import { useEffect, useRef, useState } from 'react';
import { useIsPresent } from 'motion/react';
import { backend, describeError, isDesktop } from '../api/backend';

export function ShortcutRecorder({ label, value, disabled, onChange }: {
  label: string;
  value: string;
  disabled: boolean;
  onChange: (key: string) => Promise<void>;
}) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState('');
  const change = useRef(onChange);
  change.current = onChange;
  const present = useIsPresent();
  useEffect(() => {
    if (!recording || !present) return;
    let ready = !isDesktop();
    let saving = false;
    const cancel = () => setRecording(false);
    const capture = isDesktop() ? backend.captureShortcut(true) : Promise.resolve();
    void capture.then(() => { ready = true; }).catch(reason => { setError(describeError(reason)); cancel(); });
    const handle = async (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (event.code === 'Escape') { cancel(); return; }
      if (!ready || saving || event.repeat || event.isComposing || event.ctrlKey || event.altKey ||
          event.shiftKey || event.metaKey || !/^(Key[A-Z]|Digit[0-9]|PageUp|PageDown|ArrowUp|ArrowDown|F(?:[2-9]|1[0-2]))$/.test(event.code)) return;
      saving = true;
      try { await change.current(event.code); } finally { cancel(); }
    };
    window.addEventListener('keydown', handle, true);
    window.addEventListener('blur', cancel);
    return () => {
      window.removeEventListener('keydown', handle, true);
      window.removeEventListener('blur', cancel);
      if (isDesktop()) void capture.then(() => backend.captureShortcut(false)).catch(console.error);
    };
  }, [recording, present]);

  return <div className="shortcut-recorder">
    <button type="button" className="ui-button shortcut-key" disabled={disabled}
      aria-label={label + ' ' + value} aria-pressed={recording}
      onBlur={() => setRecording(false)}
      onClick={() => { setError(''); setRecording(!recording); }}>
      {recording ? '按下按键' : value.replace(/^(Key|Digit)/, '')}
    </button>
    {error && <span role="status">{error}</span>}
  </div>;
}
