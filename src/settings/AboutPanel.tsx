// 关于页复用官网链接和二维码，恢复与更新继续使用设置页的操作流程。
import type { AppRelease } from '../api/contracts';

const branding = new URL('../../assets/branding/logo-combined.svg', import.meta.url).href;
const darkBranding = new URL('../../assets/branding/logo-combined-dark.svg', import.meta.url).href;
const website = 'http://teddy-personal.cloud:22830';
const resources = [
  { title: '官网', href: website, label: 'teddy-personal.cloud:22830', qr: 'site-qr.svg' },
  { title: 'GitHub', href: 'https://github.com/Teddy-12345', label: 'github.com/Teddy-12345', qr: 'github-teddy-12345-qr.png' },
];

export function AboutPanel({ platform, version, busy, reset, checkUpdate, update }: {
  platform: string;
  version: string;
  busy: boolean;
  reset: (factory: boolean) => void;
  checkUpdate: () => void;
  update: AppRelease | null | undefined;
}) {
  return <section className="flashbox-about" aria-label="关于 FlashBox">
    <div className="flashbox-about-panel">
      <div className="flashbox-about-identity">
        <img className="brand-light" src={branding} alt="FlashBox" draggable={false} />
        <img className="brand-dark" src={darkBranding} alt="FlashBox" draggable={false} />
        <dl className="flashbox-about-build">
          <div><dt>平台</dt><dd>{platform}</dd></div>
          <div><dt>版本</dt><dd>v{version}</dd></div>
        </dl>
      </div>
      {resources.map(({ title, href, label, qr }) => (
        <div className="flashbox-about-resource" key={title}>
          <div><h3>{title}</h3><a href={href} target="_blank" rel="noopener noreferrer" draggable={false}>{label}</a></div>
          <img src={'/media/about/' + qr} alt={title + '二维码'} draggable={false} />
        </div>
      ))}
    </div>
    <div className="flashbox-about-recovery">
      <button className="ui-button" disabled={busy} onClick={() => reset(false)}>恢复默认设置</button>
      <button className="ui-button" disabled={busy} onClick={() => reset(true)}>恢复出厂设置</button>
    </div>
    <div className="flashbox-about-footer">
      {update === null && <p role="status">已是最新版</p>}
      {update && <div className="flashbox-about-update" role="status">
        <strong>{update.title}</strong>
        <p>{update.message}</p>
        <a href={website + '/projects/flashbox'} target="_blank" rel="noopener noreferrer">前往官网下载</a>
      </div>}
      <div className="flashbox-about-links">
        <button type="button" className="about-text-action" disabled={busy || platform === 'Android'} onClick={checkUpdate}>检查更新</button>
        <span aria-hidden="true"></span>
        <a href={website + '/legal/privacy'} target="_blank" rel="noopener noreferrer" draggable={false}>隐私政策</a>
      </div>
    </div>
  </section>;
}

