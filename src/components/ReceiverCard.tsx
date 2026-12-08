import { useEffect, useRef, useState, type ReactNode } from "react";
import { CircleHelp, RefreshCw, WifiOff, TriangleAlert, LoaderCircle } from "lucide-react";
import { formatPairCode, newPairCode, type ReceiverStatus } from "../lib/receiver";

interface ReceiverCardProps {
  status: ReceiverStatus | null;
  /** Name of the phone that connected most recently in this session. */
  lastDevice: string | null;
  /** Offer connection help (no phone has connected for a while). */
  showHelp: boolean;
  onHelp: () => void;
}

/** The navy doorway card: QR code, or the address and 6-digit code to type. */
export function ReceiverCard({ status, lastDevice, showHelp, onHelp }: ReceiverCardProps) {
  const [pulseKey, setPulseKey] = useState(0);
  const previousDevice = useRef<string | null>(null);

  useEffect(() => {
    if (lastDevice && lastDevice !== previousDevice.current) setPulseKey((k) => k + 1);
    previousDevice.current = lastDevice;
  }, [lastDevice]);

  const ready = Boolean(status?.running && status.address && status.qrSvg);

  return (
    <section aria-labelledby="scan-heading" className="bento-hero rounded-[28px] p-6 flex flex-col min-h-0 overflow-y-auto sendme-scroll">
      <svg className="hero-blades" viewBox="0 0 150 120" aria-hidden="true" focusable="false">
        <polygon points="21,-30 89,-30 199,122 131,122" fill="#FFFFFF" />
        <polygon points="110.7,0 186,0 175,28 131,28" fill="var(--brand-blade-1)" />
      </svg>
      <h1 id="scan-heading" className="text-[28px] leading-[1.15] font-semibold tracking-[-0.02em]">
        Scan to send
      </h1>
      <p className="mt-2 text-sm leading-relaxed text-[var(--text-on-hero-muted)]" aria-live="polite">
        {lastDevice ? (
          <>
            <span className="font-semibold text-[var(--text-on-hero)]">{lastDevice}</span> is connected.
          </>
        ) : (
          "Point your phone's camera at the code to open Sendme in its browser."
        )}
      </p>

      <div
        key={pulseKey}
        className={`mt-5 mx-auto w-full max-w-[236px] aspect-square rounded-[20px] bg-white p-3 ${pulseKey ? "connect-pulse" : ""}`}
      >
        <QrSlot status={status} />
      </div>

      {ready && status && (
        <div className="mt-5 pt-4 border-t border-white/12">
          <p className="text-xs font-medium text-[var(--text-on-hero-muted)]">Or type this in your phone's browser</p>
          <p className="mt-1 font-address text-[15px] text-[var(--text-on-hero)] select-text">{status.address}</p>
          <div className="mt-3 flex items-end justify-between gap-3">
            <div>
              <p className="text-xs font-medium text-[var(--text-on-hero-muted)]">Then enter this code</p>
              <p className="mt-0.5 text-[30px] leading-none font-semibold tabular tracking-[0.04em] select-text">
                {formatPairCode(status.pairCode)}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void newPairCode()}
              className="h-9 w-9 shrink-0 rounded-xl inline-flex items-center justify-center bg-[var(--surface-hero-elevated)] text-[var(--text-on-hero-muted)] hover:text-[var(--text-on-hero)] transition-colors"
              aria-label="Show a new code"
              title="Show a new code"
            >
              <RefreshCw size={16} strokeWidth={1.75} aria-hidden="true" />
            </button>
          </div>
        </div>
      )}

      {showHelp && (
        <button
          type="button"
          data-help-toggle
          onClick={onHelp}
          className="mt-5 -mx-1 px-1 self-start inline-flex items-center gap-1.5 rounded-md text-xs font-semibold text-[var(--text-on-hero)] underline decoration-[var(--text-on-hero-muted)] underline-offset-4 hover:decoration-[var(--text-on-hero)]"
        >
          <CircleHelp size={15} strokeWidth={1.75} aria-hidden="true" />
          Phone can't connect?
        </button>
      )}

      <StatusLine status={status} />
    </section>
  );
}

function QrSlot({ status }: { status: ReceiverStatus | null }) {
  if (!status) {
    return (
      <Placeholder icon={<LoaderCircle size={28} strokeWidth={1.75} className="animate-spin" />} title="Starting receiver…" />
    );
  }
  if (status.error) {
    return <Placeholder icon={<TriangleAlert size={28} strokeWidth={1.75} />} title="Not receiving" text={status.error} />;
  }
  if (!status.running) {
    return (
      <Placeholder icon={<LoaderCircle size={28} strokeWidth={1.75} className="animate-spin" />} title="Starting receiver…" />
    );
  }
  if (!status.qrSvg || !status.address) {
    return (
      <Placeholder
        icon={<WifiOff size={28} strokeWidth={1.75} />}
        title="No network"
        text="Connect this laptop to Wi-Fi, the same network as your phone."
      />
    );
  }
  return (
    <img
      src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(status.qrSvg)}`}
      alt={`QR code that opens ${status.address} on your phone`}
      className="h-full w-full"
      draggable={false}
    />
  );
}

function Placeholder({ icon, title, text }: { icon: ReactNode; title: string; text?: string }) {
  return (
    <div className="h-full w-full rounded-xl border-2 border-dashed border-[#c7d2e4] flex flex-col items-center justify-center gap-2.5 text-center px-5">
      <span className="text-[#5b6780]" aria-hidden="true">
        {icon}
      </span>
      <p className="text-sm font-semibold text-[#26324a]">{title}</p>
      {text && <p className="text-xs leading-snug text-[#4b5770]">{text}</p>}
    </div>
  );
}

function StatusLine({ status }: { status: ReceiverStatus | null }) {
  let dot = "var(--hero-warning-dot)";
  let label = "Starting";
  if (status?.error) {
    dot = "var(--hero-failed-dot)";
    label = "Not receiving";
  } else if (status?.running && status.addresses.length > 0) {
    dot = "var(--hero-saved-dot)";
    label = `Receiving on ${status.addresses[0].adapter}`;
  } else if (status?.running) {
    label = "Waiting for a network";
  }
  return (
    <div className="mt-auto pt-5 flex items-center gap-2 text-xs font-medium text-[var(--text-on-hero-muted)]">
      <span className="h-2 w-2 shrink-0 rounded-full" style={{ background: dot }} aria-hidden="true" />
      <span className="truncate">{label}</span>
      {status?.port != null && <span className="ml-auto tabular">Port {status.port}</span>}
    </div>
  );
}
