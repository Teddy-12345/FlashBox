// 跨进程契约使用 camelCase，与 Rust 类型保持同步。
export interface AppInfo { name: string; version: string; apiVersion: number }
export interface AppError { code: string; message: string }
export type Theme = 'light' | 'dark' | 'system';
export interface Settings {
  theme: Theme;
  pauseInBackground: boolean;
  bossKey: string;
  fullscreenKey: string;
  pauseKey: string;
}
export interface Locations { dataParent: string; downloadParent: string }
export type LocationKind = 'data' | 'download';
export interface SaveSlot { key: string; label: string }
export interface AppRelease { version: string; title: string; message: string }
export type VariantKind = 'original' | 'invincible' | 'modified' | 'completed' | 'other';
export interface GameControl { input: string; action: string }
export interface GameMetadata {
  title: string;
  description: string;
  genre: string;
  controls: GameControl[];
  variant: { kind: VariantKind; label: string };
}
export interface LibraryGame extends GameMetadata {
  id: string;
  namespace: 'offical' | 'user';
  logoUrl: string | null;
  screenshotUrls: string[];
  favorite: boolean;
  installed: boolean;
  playable: boolean;
  lastPlayedAt: number | null;
}
export interface PlaybackSession {
  sessionId: string;
  frameUrl: string;
  gameUrl: string;
  resourceBase?: string;
  saves: Record<string, string>;
}

export interface DropImportResult { added: number; errors: string[] }
