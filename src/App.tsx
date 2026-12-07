import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Inbox } from "lucide-react";
import { BrandLogo } from "./components/BrandLogo";
import { ReceiverCard } from "./components/ReceiverCard";
import {
  EVENT_CHANNEL,
  STATUS_CHANNEL,
  getReceiverStatus,
  type ReceiverEvent,
  type ReceiverStatus,
} from "./lib/receiver";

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
  const [lastDevice, setLastDevice] = useState<string | null>(null);

  const refresh = useCallback(() => {
    getReceiverStatus()
      .then(setStatus)
      // Outside Tauri (plain `npm run dev` in a browser) there is no backend.
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    invoke<AppInfo>("app_info").then(setInfo).catch(() => setInfo(null));
    refresh();
    const timer = window.setInterval(refresh, STATUS_REFRESH_MS);

    const unlisten = [
      listen(STATUS_CHANNEL, refresh),
      listen<ReceiverEvent>(EVENT_CHANNEL, ({ payload }) => {
        if (payload.type === "pair:code-changed") {
          setStatus((s) => (s ? { ...s, pairCode: payload.code } : s));
        } else if (payload.type === "device:seen" || payload.type === "device:paired") {
          setLastDevice(payload.device);
        }
      }),
    ];

    return () => {
      window.clearInterval(timer);
      unlisten.forEach((p) => p.then((stop) => stop()).catch(() => undefined));
    };
  }, [refresh]);

  return (
    <div className="h-full flex flex-col">
      <header className="flex items-center gap-3 px-5 pt-4 pb-3">
        <BrandLogo size={32} />
        <span className="text-[17px] font-semibold tracking-[-0.01em]">Sendme</span>
        {info && (
          <span className="ml-auto text-xs font-medium text-[var(--text-muted)] tabular">v{info.version}</span>
        )}
      </header>

      <main className="flex-1 min-h-0 grid grid-cols-[340px_1fr] gap-4 px-5 pb-5">
        <ReceiverCard status={status} lastDevice={lastDevice} />

        <section aria-labelledby="transfers-heading" className="bento-card rounded-[24px] flex flex-col min-h-0">
          <div className="px-6 pt-6 pb-3">
            <h2 id="transfers-heading" className="text-[17px] font-semibold">
              Transfers
            </h2>
          </div>

          <div className="flex-1 flex flex-col items-center justify-center text-center px-8 pb-10">
            <div className="h-12 w-12 rounded-2xl bg-[var(--surface-tile)] flex items-center justify-center">
              <Inbox size={20} strokeWidth={1.75} className="text-[var(--text-secondary)]" aria-hidden="true" />
            </div>
            <p className="mt-4 text-[15px] font-semibold">Nothing received yet</p>
            <p className="mt-1.5 max-w-[42ch] text-sm leading-relaxed text-[var(--text-secondary)]">
              Photos, videos and albums you send from your phone will show up here, grouped by album.
            </p>
            {status && (
              <p className="mt-4 text-xs text-[var(--text-muted)]">
                Saving to <span className="font-address select-text">{status.saveRoot}</span>
              </p>
            )}
          </div>
        </section>
      </main>
    </div>
  );
}
