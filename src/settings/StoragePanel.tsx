// 存储路径草稿和目录操作复用 WebTV 的面板布局。
import { backend } from '../api/backend';
import type { LocationKind, Locations } from '../api/contracts';
import { SettingIcon, type Confirm, type Run } from './SettingsActions';

const displayPath = (path?: string) =>
  path?.replace(/^\\\\\?\\UNC\\/i, '\\\\').replace(/^\\\\\?\\/, '') ?? '—';

export function StoragePanel({ locations, onChange, confirm, run }: {
  locations: Locations | null;
  onChange: (value: Locations) => void;
  confirm: Confirm;
  run: Run;
}) {
  const paths = locations;
  const android = /Android/i.test(navigator.userAgent);
  const choose = (kind: LocationKind, field: keyof Locations) => run(async () => {
    const selected = await backend.chooseLocation(kind);
    if (!selected || !paths || displayPath(paths[field]) === displayPath(selected)) return;
    const next = { ...paths, [field]: selected };
    confirm({
      title: '修改存储地址',
      message: '确认后，FlashBox 会把相关文件移到新地址。',
      error: '移动失败',
      action: async () => onChange(await backend.moveLocations(next)),
    });
  }, '选择目录失败');

  return <div className="storage-settings">
      {([
        ['数据地址', 'data', 'dataParent'],
        ['下载地址', 'download', 'downloadParent'],
      ] as const).map(([label, kind, field]) => <div className="directory-row" key={field}>
        <span className="directory-label">{label}</span>
        <span className="directory-path" title={displayPath(paths?.[field])}>{displayPath(paths?.[field])}</span>
        <div className="directory-actions">
          {!android && <button className="st-icon-button" type="button" aria-label={'选择' + label} disabled={!paths} onClick={() => choose(kind, field)}><SettingIcon name="more" /></button>}
          <button className="st-icon-button" type="button" aria-label={'打开' + label} disabled={!paths} onClick={() => run(() => backend.openLocation(kind), '打开目录失败')}>
            <SettingIcon name="folder" />
          </button>
        </div>
      </div>)}
  </div>;
}
