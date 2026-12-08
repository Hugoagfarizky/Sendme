import { invoke } from "@tauri-apps/api/core";

export interface LanAddress {
  adapter: string;
  ip: string;
}

export interface ReceiverStatus {
  running: boolean;
  port: number | null;
  addresses: LanAddress[];
  address: string | null;
  url: string | null;
  qrSvg: string | null;
  pairCode: string;
  saveRoot: string;
  error: string | null;
}

/** Events from `sendme_core::Event`, as forwarded on the "sendme-event" channel. */
export type ReceiverEvent =
  | { type: "device:seen"; device: string; ip: string }
  | { type: "device:paired"; device: string; ip: string }
  | { type: "pair:code-changed"; code: string }
  | {
      type: "batch:started";
      batchId: string;
      device: string;
      folder: string;
      dir: string;
      fileCount: number;
      totalBytes: number;
      skipCount: number;
      skipBytes: number;
    }
  | { type: "batch:grown"; batchId: string; addedFiles: number; addedBytes: number; skipCount: number; skipBytes: number }
  | { type: "file:progress"; batchId: string; fileId: string; name: string; received: number; size: number }
  | { type: "file:done"; batchId: string; fileId: string; status: "saved" | "skipped"; path: string; size: number }
  | { type: "file:failed"; batchId: string; fileId: string; name: string; size: number; reason: string }
  | { type: "batch:finished"; batchId: string; folder: string; saved: number; skipped: number; failed: number }
  | { type: "batch:cancelled"; batchId: string };

export const EVENT_CHANNEL = "sendme-event";
export const STATUS_CHANNEL = "receiver-changed";

export function getReceiverStatus(): Promise<ReceiverStatus> {
  return invoke<ReceiverStatus>("receiver_status");
}

export function newPairCode(): Promise<string> {
  return invoke<string>("new_pair_code");
}

/** "482913" → "482 913", easier to read aloud and type. */
export function formatPairCode(code: string): string {
  return code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code;
}

export type Theme = "system" | "light" | "dark";

export interface Settings {
  saveRoot: string;
  theme: Theme;
  port: number;
}

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

export function setSaveRoot(path: string): Promise<Settings> {
  return invoke<Settings>("set_save_root", { path });
}

export function setTheme(theme: Theme): Promise<Settings> {
  return invoke<Settings>("set_theme", { theme });
}

/** Open a folder in Explorer. Rejects with a readable message. */
export function openFolder(path: string): Promise<void> {
  return invoke<void>("open_folder", { path });
}

/** Match the page's colours to the theme setting (the title bar follows in Rust). */
export function applyThemeToPage(theme: Theme): void {
  document.documentElement.style.colorScheme = theme === "system" ? "light dark" : theme;
}

/** A finished album, kept across restarts (history.json). */
export interface HistoryEntry {
  id: string;
  device: string;
  folder: string;
  dir: string;
  fileCount: number;
  totalBytes: number;
  saved: number;
  skipped: number;
  failed: number;
  cancelled: boolean;
  finishedAt: number;
}

export function getHistory(): Promise<HistoryEntry[]> {
  return invoke<HistoryEntry[]>("get_history");
}

export function clearHistory(): Promise<void> {
  return invoke<void>("clear_history");
}

/** Adds a Windows Firewall rule through a UAC prompt. */
export function allowInFirewall(): Promise<"added" | "alreadyAllowed"> {
  return invoke<"added" | "alreadyAllowed">("allow_in_firewall");
}

export function openWifiSettings(): Promise<void> {
  return invoke<void>("open_wifi_settings");
}
