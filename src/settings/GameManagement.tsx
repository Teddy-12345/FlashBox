// 数据页使用浮动存档下拉，展开时保持所有列表分隔线不动。
import { useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { backend, isDesktop } from '../api/backend';
import type { LibraryGame, SaveSlot } from '../api/contracts';
import { placeholder } from '../library/model';
import { SettingIcon, type Confirm, type Run } from './SettingsActions';
import { uninstallPrompt } from './Uninstall';

export function GameManagement({ confirm, run, changed }: { confirm: Confirm; run: Run; changed: () => Promise<void> }) {
  const [games, setGames] = useState<LibraryGame[]>([]);
  const [game, setGame] = useState<LibraryGame>();
  const [slots, setSlots] = useState<SaveSlot[] | null>(null);
  const popover = useRef<HTMLDivElement>(null);
  const sequence = useRef(0);
  const anchor = useRef<HTMLButtonElement>(null);
  const [expandedId, setExpandedId] = useState('');
  const panelId = useId();

  const place = () => {
    const panel = popover.current;
    const trigger = anchor.current;
    if (!panel || !trigger || !panel.matches(':popover-open')) return;
    const arrow = trigger.querySelector('.management-disclosure')!.getBoundingClientRect();
    const row = trigger.closest('.management-row')!.getBoundingClientRect();
    const roomBelow = innerHeight - row.bottom - 18;
    const roomAbove = row.top - 18;
    const above = panel.offsetHeight > roomBelow && roomAbove > roomBelow;
    panel.dataset.side = above ? 'above' : 'below';
    panel.style.left = Math.max(12, Math.min(arrow.right - panel.offsetWidth, innerWidth - panel.offsetWidth - 12)) + 'px';
    panel.style.top = (above ? Math.max(12, row.top - panel.offsetHeight - 8)
      : Math.max(12, Math.min(row.bottom + 8, innerHeight - panel.offsetHeight - 12))) + 'px';
  };
  useLayoutEffect(place, [game, slots]);
  useEffect(() => {
    const dismiss = (event: PointerEvent) => {
      const panel = popover.current;
      const target = event.target;
      if (target instanceof Node && panel?.matches(':popover-open') &&
          !panel.contains(target) && !anchor.current?.contains(target)) panel.hidePopover();
    };
    const escape = (event: KeyboardEvent) => {
      const panel = popover.current;
      if (event.key === 'Escape' && panel?.matches(':popover-open')) {
        event.preventDefault();
        panel.hidePopover();
        anchor.current?.focus();
      }
    };
    document.addEventListener('pointerdown', dismiss, true);
    document.addEventListener('keydown', escape);
    window.addEventListener('resize', place);
    document.addEventListener('scroll', place, true);
    return () => {
      document.removeEventListener('pointerdown', dismiss, true);
      document.removeEventListener('keydown', escape);
      window.removeEventListener('resize', place);
      document.removeEventListener('scroll', place, true);
    };
  }, []);
  const refresh = async () => { setGames(await backend.listGames()); await changed(); };
  useEffect(() => {
    if (isDesktop()) run(async () => { setGames(await backend.listGames()); }, '读取游戏库失败');
  }, []);
  const openSaves = (selected: LibraryGame, button: HTMLButtonElement) => {
    const panel = popover.current!;
    if (panel.matches(':popover-open') && game?.id === selected.id) { panel.hidePopover(); return; }
    const id = ++sequence.current;
    anchor.current = button;
    setGame(selected);
    setSlots(null);
    setExpandedId(selected.id);
    if (!panel.matches(':popover-open')) panel.showPopover();
    place();
    void backend.listSaveSlots(selected.id).then(entries => {
      if (id === sequence.current) setSlots(entries);
    }).catch(() => {
      if (id === sequence.current) {
        panel.hidePopover();
        confirm({ title: '读取存档失败', message: '无法读取这个游戏的存档。' });
      }
    });
  };

  return <div className="game-management">
    {games.filter(item => item.installed).map(item => <section className="management-item" key={item.id}>
      <div className="management-row">
        <button type="button" className="management-game" aria-haspopup="dialog" aria-expanded={expandedId === item.id} aria-controls={panelId} onClick={event => openSaves(item, event.currentTarget)}>
          <img src={item.logoUrl ?? placeholder} alt="" /><span>{item.title}</span><span className="management-disclosure"><SettingIcon name="disclosure" /></span>
        </button>
        <button type="button" className="st-icon-button" aria-label={item.favorite ? '取消收藏' : '收藏'} aria-pressed={item.favorite} onClick={() =>
          run(async () => { await backend.setGameFavorite(item.id, !item.favorite); await refresh(); }, '修改收藏失败')}><SettingIcon name={item.favorite ? 'star_filled' : 'star'} /></button>
        <button type="button" className="st-icon-button delete-action" aria-label="卸载游戏"
          onClick={() => confirm(uninstallPrompt(item, refresh))}><SettingIcon name="trash" /></button>
      </div>
    </section>)}
    <div ref={popover} id={panelId} popover="manual" className="management-saves" role="dialog" aria-label="存档管理"
      onToggle={event => {
        if (event.newState === 'closed') {
          sequence.current++;
          setExpandedId('');
        }
      }}>
      <h3 className="management-saves-heading">存档</h3>
      <div className="management-saves-list">
      {!slots?.length && <span className="management-empty">{slots ? '暂无存档' : '正在读取存档…'}</span>}
      {game && slots?.map(slot => <div className="management-save-slot" key={slot.key}>
        <span>{slot.label}</span>
        <button type="button" className="st-icon-button delete-action" aria-label={'删除' + slot.label} onClick={() => {
          popover.current?.hidePopover();
          confirm({
            title: '删除存档', message: '删除后无法恢复此存档。', error: '删除存档失败', danger: true,
            action: async () => { await backend.deleteSaveSlot(game.id, slot.key); },
          });
        }}><SettingIcon name="trash" /></button>
      </div>)}
      </div>
    </div>
  </div>;
}


