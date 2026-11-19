// 与主界面交换单个游戏会话，逐条转发 Ruffle 的原生存档。
let started = false;
let acknowledgeFlush;
let togglePause;
let forcePause;
let updateBackground;
let activePlayer;
window.addEventListener('message', async event => {
  const message = event.data;
  if (event.source !== parent) return;
  if (message?.type === 'flashbox-flush') {
    acknowledgeFlush?.(message.sessionId);
    return;
  }
  if (message?.type === 'flashbox-toggle-pause') {
    togglePause?.(message.sessionId);
    return;
  }
  if (message?.type === 'flashbox-pause') {
    forcePause?.(message.sessionId);
    return;
  }
  if (message?.type === 'flashbox-background') {
    updateBackground?.(message.sessionId, message.hidden);
    return;
  }
  if (message?.type !== 'flashbox-init' || started) return;
  started = true;
  const send = (type, payload = {}) => parent.postMessage({ type, sessionId: message.sessionId, ...payload }, '*');
  window.addEventListener('keydown', event => {
    if (event.key === 'Escape') send('flashbox-exit-fullscreen');
    if (!message.shortcutKeys?.includes(event.code) || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (!event.repeat) send('flashbox-shortcut', { code: event.code });
  }, { capture: true });
  acknowledgeFlush = sessionId => {
    if (sessionId !== message.sessionId) return;
    try {
      // Ruffle 从页面移除时会销毁实例并写出仍在内存中的 SharedObject。
      togglePause = undefined;
      forcePause = undefined;
      updateBackground = undefined;
      activePlayer?.remove();
    } finally {
      activePlayer = undefined;
      send('flashbox-flushed');
    }
  };
  const entries = new Map(Object.entries(message.saves));
  try {
    const storage = {
      getItem: key => entries.get(key) ?? null,
      key: index => [...entries.keys()][index] ?? null,
      get length() { return entries.size; },
      setItem(key, value) {
        if (typeof value !== 'string' || !key.length || key.length > 1024 || value.length > 524288) throw new Error('Save limit');
        const otherSize = [...entries].reduce((size, [name, entry]) => name === key ? size : size + entry.length, 0);
        if (otherSize + value.length > 3145728) throw new Error('Save limit');
        entries.set(key, value);
        send('flashbox-save', { key, data: value });
      },
      removeItem(key) {
        entries.delete(key);
        send('flashbox-save', { key, data: null });
      },
    };
    // Ruffle 的 WebAssembly 绑定通过属性下标读、写和删除 Storage 项。
    const indexedStorage = new Proxy(storage, {
      get(target, key, receiver) {
        return entries.has(key) ? entries.get(key) : Reflect.get(target, key, receiver);
      },
      set(_target, key, value) {
        if (typeof key !== 'string') return false;
        storage.setItem(key, value);
        return true;
      },
      deleteProperty(_target, key) {
        if (typeof key !== 'string') return false;
        storage.removeItem(key);
        return true;
      },
    });
    Object.defineProperty(window, 'localStorage', { value: indexedStorage });
    const script = document.createElement('script');
    script.src = location.hostname === 'flashbox-media.localhost' || location.protocol === 'flashbox-media:'
      ? './ruffle.js' : '../ruffle/ruffle.js';
    await new Promise((resolve, reject) => {
      script.onload = resolve;
      script.onerror = reject;
      document.head.append(script);
    });
    const player = window.RufflePlayer.newest().createPlayer();
    activePlayer = player;
    document.body.replaceChildren(player);
    let readyTimeout;
    const painted = new Promise((resolve, reject) => {
      readyTimeout = window.setTimeout(() => reject(new Error('Flash stage did not load')), 20000);
      player.addEventListener('loadeddata', () => {
        // 让 WebView 有机会提交首帧，再切换到游戏画面。
        requestAnimationFrame(() => requestAnimationFrame(resolve));
      }, { once: true });
    });
    try {
      await Promise.all([painted, player.ruffle().load({
        url: message.gameUrl,
        base: message.resourceBase ?? null,
        allowScriptAccess: false,
        allowNetworking: 'none',
        autoplay: 'on',
        letterbox: 'on',
        splashScreen: false,
        unmuteOverlay: 'hidden',
        contextMenu: false,
      })]);
    } finally {
      window.clearTimeout(readyTimeout);
    }
    const playback = player.ruffle();
    let manuallyPaused = false;
    let background = false;
    const applyPause = () => {
      if (manuallyPaused || background) {
        if (!playback.suspended) playback.suspend();
      } else if (playback.suspended) playback.resume();
    };
    togglePause = sessionId => {
      if (sessionId !== message.sessionId) return;
      manuallyPaused = !manuallyPaused;
      applyPause();
      send('flashbox-pause-state', { paused: manuallyPaused });
    };
    forcePause = sessionId => {
      if (sessionId !== message.sessionId) return;
      manuallyPaused = true;
      applyPause();
      send('flashbox-pause-state', { paused: true });
    };
    updateBackground = (sessionId, hidden) => {
      if (sessionId !== message.sessionId || typeof hidden !== 'boolean') return;
      background = hidden;
      applyPause();
    };
    if (message.touch) mountTouchControls(player, message.touch, profile => send('flashbox-touch-profile', { profile }));
    send('flashbox-ready');
  } catch (error) {
    console.error(error);
    send('flashbox-error');
  }
});

document.addEventListener('contextmenu', event => event.preventDefault(), true);
 
// 触控按键在隔离播放页内转换为 Ruffle 的键盘输入。
function mountTouchControls(player, config, save) {
  const arrows = ['ArrowUp', 'ArrowLeft', 'ArrowDown', 'ArrowRight'];
  const glyphs = ['↑', '←', '↓', '→', '⤒', '⚔', '◇'];
  const labels = ['上', '左', '下', '右', '跳跃', '攻击', '交互'];
  const panel = document.createElement('div');
  panel.className = 'touch-controls';
  const toolbar = document.createElement('div');
  toolbar.className = 'touch-toolbar';
  const button = (text, label = text) => {
    const item = document.createElement('button');
    item.type = 'button';
    item.textContent = text;
    item.setAttribute('aria-label', label);
    return item;
  };
  const mode = document.createElement('select');
  mode.setAttribute('aria-label', '触控模式');
  for (const [value, name] of [['tap','点击'], ['keys','方向与动作'], ['aim','触屏射击'], ['fps','第一人称射击']]) {
    mode.add(new Option(name, value));
  }
  mode.value = config.mode;
  const edit = button('映射');
  const tray = document.createElement('div');
  tray.className = 'touch-editor';
  tray.hidden = true;
  const size = document.createElement('input');
  size.type = 'range';
  size.min = '34';
  size.max = '100';
  size.value = config.size ?? 56;
  size.setAttribute('aria-label', '按键大小');
  const add = button('添加字母键');
  const sizeLabel = document.createElement('label');
  sizeLabel.append('按键大小', size);
  tray.append(sizeLabel, add);
  toolbar.append(mode, edit, tray);
  panel.append(toolbar);
  document.body.append(panel);
  const held = new Map();
  let stopAim = () => {};
  const target = () => player.shadowRoot?.querySelector('canvas') ?? player;
  const dispatch = (type, code) => {
    const key = code === 'Space' ? ' ' : code.startsWith('Key') ? code.slice(3).toLowerCase() : code;
    const keyCode = code === 'Space' ? 32 : arrows.includes(code) ? { ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40 }[code] : code.startsWith('Key') ? code.charCodeAt(3) : 0;
    target().dispatchEvent(new KeyboardEvent(type, { code, key, keyCode, which: keyCode, bubbles: true, composed: true, cancelable: true }));
  };
  const release = id => {
    const code = held.get(id);
    held.delete(id);
    if (code === 'fire') mouse('pointerup', 0);
    else if (code && !Array.from(held.values()).includes(code)) dispatch('keyup', code);
  };
  const releaseAll = () => Array.from(held.keys()).forEach(release);
  window.addEventListener('blur', releaseAll);
  document.addEventListener('visibilitychange', releaseAll);
  const positions = [[14,55],[7,69],[14,83],[21,69],[88,63],[80,72],[92,83]];
  const render = () => {
    releaseAll();
    stopAim();
    panel.querySelectorAll('.touch-key,.touch-aim,.touch-bind').forEach(item => item.remove());
    panel.style.setProperty('--touch-size', size.value + 'px');
    if (config.mode === 'tap') return;
    config.keys.forEach((code, index) => {
      const fixed = index < labels.length;
      const action = fixed ? labels[index] : code.replace(/^Key/, '');
      const key = button(fixed ? glyphs[index] : action, action);
      key.className = 'touch-key';
      const position = config.positions[index] ?? positions[index] ?? [Math.max(34, 78 - (index - 7) * 8), 89];
      const place = () => {
        key.style.left = position[0] + '%';
        key.style.top = position[1] + '%';
      };
      place();
      let dragged = false;
      key.onpointerdown = event => {
        event.preventDefault();
        key.setPointerCapture(event.pointerId);
        dragged = false;
        if (!tray.hidden) return;
        if (config.mode === 'fps' && index === 5) {
          mouse('pointerdown', 1);
          held.set(event.pointerId, 'fire');
        } else {
          if (!Array.from(held.values()).includes(code)) dispatch('keydown', code);
          held.set(event.pointerId, code);
        }
        key.dataset.active = 'true';
      };
      key.onpointermove = event => {
        if (tray.hidden || !key.hasPointerCapture(event.pointerId)) return;
        dragged = true;
        position[0] = Math.min(94, Math.max(6, event.clientX / innerWidth * 100));
        position[1] = Math.min(93, Math.max(16, event.clientY / innerHeight * 100));
        place();
      };
      key.onlostpointercapture = event => {
        release(event.pointerId);
        delete key.dataset.active;
        if (dragged) {
          config.positions[index] = position;
          save(config);
        }
      };
      const bind = document.createElement('label');
      bind.className = 'touch-bind';
      bind.textContent = action;
      const select = document.createElement('select');
      for (const option of [...arrows, 'Space', 'Enter', 'ShiftLeft', 'ControlLeft', ...Array.from('ABCDEFGHIJKLMNOPQRSTUVWXYZ', c => 'Key' + c)]) {
        select.add(new Option(option.replace(/^Key/, ''), option));
      }
      select.value = code;
      select.onchange = () => {
        config.keys[index] = select.value;
        save(config);
        render();
      };
      bind.append(select);
      if (!fixed) {
        const remove = button('×', '移除 ' + action);
        remove.onclick = () => {
          config.keys.splice(index, 1);
          config.positions.splice(index, 1);
          save(config);
          render();
        };
        bind.append(remove);
      }
      tray.append(bind);
      panel.append(key);
    });
    if (config.mode === 'aim') {
      const aim = button('◎', '瞄准摇杆');
      aim.className = 'touch-key touch-aim';
      aim.style.left = '66%';
      aim.style.top = '70%';
      let timer;
      const stop = () => clearInterval(timer);
      stopAim = stop;
      aim.onpointerdown = event => {
        if (!tray.hidden) return;
        aim.setPointerCapture(event.pointerId);
        aim.onpointermove(event);
      };
      aim.onpointermove = event => {
        if (!aim.hasPointerCapture(event.pointerId)) return;
        stop();
        const bounds = aim.getBoundingClientRect();
        const vx = (event.clientX - bounds.left - bounds.width / 2) / 4;
        const vy = (event.clientY - bounds.top - bounds.height / 2) / 4;
        timer = setInterval(() => {
          cursor[0] = Math.max(0, Math.min(innerWidth - 1, cursor[0] + vx));
          cursor[1] = Math.max(0, Math.min(innerHeight - 1, cursor[1] + vy));
          aimMove();
        }, 16);
      };
      aim.onlostpointercapture = stop;
      aim.onpointercancel = stop;

    }
  };
  const cursor = [innerWidth / 2, innerHeight / 2];
  let aimPointer;
  let lastTouch;
  const mouse = (type, buttons, movementX = 0, movementY = 0) => target().dispatchEvent(new PointerEvent(type, {
    pointerId: 1, pointerType: 'mouse', isPrimary: true, clientX: cursor[0], clientY: cursor[1],
    button: type === 'pointermove' ? -1 : 0, buttons, movementX, movementY, bubbles: true, composed: true,
  }));
  const aimMove = () => mouse('pointermove', aimPointer === undefined ? 0 : 1);
  const endAim = event => {
    if (event.pointerId !== aimPointer) return;
    aimPointer = undefined;
    if (config.mode === 'aim') mouse('pointerup', 0);
  };
  for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel']) {
    window.addEventListener(type, event => {
      if (!['aim', 'fps'].includes(config.mode) || event.pointerType !== 'touch') return;
      if (event.pointerId !== aimPointer && !event.composedPath().includes(player)) return;
      event.stopImmediatePropagation();
      event.preventDefault();
      if (type === 'pointerdown' && aimPointer === undefined) {
        aimPointer = event.pointerId;
        lastTouch = [event.clientX, event.clientY];
        if (config.mode === 'aim') {
          cursor.splice(0, 2, ...lastTouch);
          aimMove();
          mouse('pointerdown', 1);
        }
      } else if (type === 'pointermove' && event.pointerId === aimPointer) {
        if (config.mode === 'fps') {
          const dx = event.clientX - lastTouch[0];
          const dy = event.clientY - lastTouch[1];
          lastTouch = [event.clientX, event.clientY];
          cursor[0] = Math.max(0, Math.min(innerWidth - 1, cursor[0] + dx));
          cursor[1] = Math.max(0, Math.min(innerHeight - 1, cursor[1] + dy));
          mouse('pointermove', Array.from(held.values()).includes('fire') ? 1 : 0, dx, dy);
        } else {
          cursor.splice(0, 2, event.clientX, event.clientY);
          aimMove();
        }
      } else if (type === 'pointerup' || type === 'pointercancel') endAim(event);
    }, { capture: true, passive: false });
  }
  mode.onchange = () => {
    if (aimPointer !== undefined) endAim({ pointerId: aimPointer });
    config.mode = mode.value;
    save(config);
    render();
  };
  edit.onclick = () => { releaseAll(); tray.hidden = !tray.hidden; };
  size.oninput = () => { config.size = Number(size.value); save(config); panel.style.setProperty('--touch-size', size.value + 'px'); };
  add.onclick = () => {
    if (config.keys.length >= 13) return;
    if (config.mode === 'tap') config.mode = mode.value = 'keys';
    config.keys.push('KeyQ');
    save(config);
    render();
  };
  render();
}
