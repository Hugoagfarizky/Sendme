import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { FolderOpen, Settings as SettingsIcon } from "lucide-react";
import { BrandLogo } from "./components/BrandLogo";
import { ReceiverCard } from "./components/ReceiverCard";
import { SettingsPanel } from "./components/SettingsPanel";
import { TransfersCard } from "./components/TransfersCard";
import {
  EVENT_CHANNEL,
  STATUS_CHANNEL,
  applyThemeToPage,
  getReceiverStatus,
  getSettings,
  openFolder,
  type ReceiverEvent,
  type ReceiverStatus,
  type Settings,
} from "./lib/receiver";
import { isClearable, reduceBatches, type Batch } from "./lib/transfers";

interface AppInfo {
  name: string;
  version: string;
  defaultPort: number;
}

/** Network changes (switching Wi-Fi) are picked up by re-reading the status. */
const STATUS_REFRESH_MS = 5000;

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [status, setStatus] = useState<ReceiverStatus | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [lastDevice, setLastDevice] = useState<string | null>(null);
  const [batches, setBatches] = useState<Batch[]>([]);
  const [now, setNow] = useState(() => Date.now());

  const refresh = useCallback(() => {
    getReceiverStatus()
      .then(setStatus)
      // Outside Tauri (plain `npm run dev` in a browser) there is no backend.
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    invoke<AppInfo>("app_info").then(setInfo).catch(() => setInfo(null));
    getSettings()
      .then((loaded) => {
        setSettings(loaded);
        applyThemeToPage(loaded.theme);
      })
      .catch(() => undefined);
    refresh();
    const statusTimer = window.setInterval(refresh, STATUS_REFRESH_MS);
    const clock = window.setInterval(() => setNow(Date.now()), STATUS_REFRESH_MS);

    const unlisten = [
      listen(STATUS_CHANNEL, refresh),
      listen<ReceiverEvent>(EVENT_CHANNEL, ({ payload }) => {
        if (payload.type === "pair:code-changed") {
          setStatus((s) => (s ? { ...s, pairCode: payload.code } : s));
        } else if (payload.type === "device:seen" || payload.type === "device:paired") {
          setLastDevice(payload.device);
        } else {
          if (payload.type === "batch:started") setLastDevice(payload.device);
          setBatches((current) => reduceBatches(current, payload));
          setNow(Date.now());
        }
      }),
    ];

    return () => {
      window.clearInterval(statusTimer);
      window.clearInterval(clock);
      unlisten.forEach((p) => p.then((stop) => stop()).catch(() => undefined));
    };
  }, [refresh]);

  const closeSettings = useCallback(() => setSettingsOpen(false), []);
  const saveRoot = settings?.saveRoot ?? status?.saveRoot ?? null;

  return (
    <div className="relative h-full flex flex-col">
      <header className="flex items-center gap-3 px-5 pt-4 pb-3">
        <BrandLogo size={32} />
        <span className="text-[17px] font-semibold tracking-[-0.01em]">Sendme</span>

        <div className="ml-auto flex items-center gap-2 min-w-0">
          {saveRoot && (
            <button
              type="button"
              onClick={() => void openFolder(saveRoot).catch(() => undefined)}
              title={`Open ${saveRoot}`}
              className="min-w-0 max-w-[420px] h-9 pl-3 pr-3.5 rounded-full inline-flex items-center gap-2 text-xs font-medium bg-[var(--surface-card)] border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
            >
              <FolderOpen size={15} strokeWidth={1.75} className="shrink-0" aria-hidden="true" />
              <span className="truncate">{saveRoot}</span>
            </button>
          )}
          <button
            type="button"
            data-settings-toggle
            onClick={() => setSettingsOpen((o) => !o)}
            aria-expanded={settingsOpen}
            aria-label="Settings"
            title="Settings"
            className={`h-9 w-9 shrink-0 rounded-full inline-flex items-center justify-center border border-[var(--border-subtle)] transition-colors ${
              settingsOpen
                ? "bg-[var(--surface-tile)] text-[var(--text-primary)]"
                : "bg-[var(--surface-card)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <SettingsIcon size={17} strokeWidth={1.75} aria-hidden="true" />
          </button>
        </div>
      </header>

      {settingsOpen && settings && (
        <SettingsPanel
          settings={settings}
          version={info?.version ?? null}
          onChange={(next) => {
            setSettings(next);
            refresh();
          }}
          onClose={closeSettings}
        />
      )}

      <main className="flex-1 min-h-0 grid grid-cols-[340px_1fr] gap-4 px-5 pb-5">
        <ReceiverCard status={status} lastDevice={lastDevice} />
        <TransfersCard
          batches={batches}
          now={now}
          saveRoot={saveRoot}
          onClearFinished={() => setBatches((current) => current.filter((b) => !isClearable(b, Date.now())))}
        />
      </main>
    </div>
  );
}
