import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Inbox, QrCode } from "lucide-react";
import { BrandLogo } from "./components/BrandLogo";

interface AppInfo {
  name: string;
  version: string;
  defaultPort: number;
}

export default function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    invoke<AppInfo>("app_info")
      .then(setInfo)
      // Outside Tauri (plain `npm run dev` in a browser) there is no backend.
      .catch(() => setInfo(null));
  }, []);

  return (
    <div className="h-full flex flex-col">
      <header className="flex items-center gap-3 px-5 pt-4 pb-3">
        <BrandLogo size={32} />
        <span className="text-[17px] font-semibold tracking-[-0.01em]">Sendme</span>
        {info && (
          <span className="ml-auto text-xs font-medium text-[var(--text-muted)] tabular">
            v{info.version}
          </span>
        )}
      </header>

      <main className="flex-1 min-h-0 grid grid-cols-[340px_1fr] gap-4 px-5 pb-5">
        <section
          aria-labelledby="scan-heading"
          className="bento-hero rounded-[28px] p-6 flex flex-col"
        >
          <h1 id="scan-heading" className="text-[28px] leading-[1.15] font-semibold tracking-[-0.02em]">
            Scan to send
          </h1>
          <p className="mt-2 text-sm leading-relaxed text-[var(--text-on-hero-muted)]">
            Point your phone's camera at the code to open Sendme in its browser.
          </p>

          <div className="mt-6 aspect-square w-full rounded-[20px] bg-white p-5">
            <div className="h-full w-full rounded-xl border-2 border-dashed border-[#c7d2e4] flex flex-col items-center justify-center gap-3 text-center px-6">
              <QrCode size={40} strokeWidth={1.5} className="text-[#7d8aa3]" aria-hidden="true" />
              <p className="text-sm font-medium text-[#3d4a63]">Receiver isn't running yet</p>
              <p className="text-xs leading-snug text-[#5b6780]">
                The QR code appears here once the receiver is built.
              </p>
            </div>
          </div>

          <div className="mt-auto pt-5 flex items-center gap-2 text-xs font-medium text-[var(--text-on-hero-muted)]">
            <span className="h-2 w-2 rounded-full bg-[var(--hero-warning-dot)]" aria-hidden="true" />
            <span>Receiver off</span>
            {info && <span className="ml-auto tabular">Port {info.defaultPort}</span>}
          </div>
        </section>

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
          </div>
        </section>
      </main>
    </div>
  );
}
