import { useEffect, useRef, useState, type ReactNode } from "react";
import { ShieldCheck, Wifi } from "lucide-react";
import { allowInFirewall, openWifiSettings, type ReceiverStatus } from "../lib/receiver";

interface HelpPanelProps {
  status: ReceiverStatus | null;
  onClose: () => void;
}

type FirewallState =
  | { kind: "idle" }
  | { kind: "working" }
  | { kind: "done"; text: string }
  | { kind: "error"; text: string };

/** "Phone can't connect?" (PRD F-08): the usual causes, in the order to check them. */
export function HelpPanel({ status, onClose }: HelpPanelProps) {
  const panel = useRef<HTMLDivElement>(null);
  const [firewall, setFirewall] = useState<FirewallState>({ kind: "idle" });
  const [wifiError, setWifiError] = useState<string | null>(null);

  useEffect(() => {
    panel.current?.querySelector<HTMLElement>("button")?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    const onPointer = (event: PointerEvent) => {
      const target = event.target as Element;
      if (panel.current && !panel.current.contains(target) && !target.closest?.("[data-help-toggle]")) onClose();
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointerdown", onPointer);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointerdown", onPointer);
    };
  }, [onClose]);

  const allow = async () => {
    setFirewall({ kind: "working" });
    try {
      const outcome = await allowInFirewall();
      setFirewall({
        kind: "done",
        text:
          outcome === "added"
            ? "Done. Phones on private networks can reach Sendme now. Try the phone again."
            : "Sendme is already allowed in Windows Firewall.",
      });
    } catch (err) {
      setFirewall({ kind: "error", text: String(err) });
    }
  };

  const network = status?.addresses[0];

  return (
    <div
      ref={panel}
      role="dialog"
      aria-labelledby="help-title"
      className="settings-panel absolute left-5 top-[60px] z-20 w-[400px] max-h-[calc(100%-80px)] overflow-y-auto sendme-scroll rounded-[24px] bg-[var(--surface-card)] border border-[var(--border-subtle)] p-5"
    >
      <h2 id="help-title" className="text-[17px] font-semibold">
        Phone can't connect?
      </h2>
      <p className="mt-1 text-sm text-[var(--text-secondary)]">Check these in order.</p>

      <ol className="mt-4 space-y-5 text-sm">
        <Step number={1} title="Same Wi-Fi on both">
          The phone has to be on the same Wi-Fi as this laptop, not on mobile data.
          {network && (
            <>
              {" "}
              This laptop is on <span className="font-semibold text-[var(--text-primary)]">{network.adapter}</span> at{" "}
              <span className="select-text">{network.ip}</span>.
            </>
          )}
        </Step>

        <Step number={2} title="Windows Firewall">
          If Windows asked about Sendme and the answer was Cancel, phones are blocked. Windows will ask for permission.
          <div className="mt-2.5">
            <button
              type="button"
              onClick={() => void allow()}
              disabled={firewall.kind === "working"}
              className="h-9 px-3.5 rounded-2xl inline-flex items-center gap-1.5 text-sm font-semibold bg-[var(--accent-solid)] text-[var(--accent-solid-text)] hover:bg-[var(--accent-solid-hover)] disabled:opacity-60 transition-colors"
            >
              <ShieldCheck size={16} strokeWidth={1.75} aria-hidden="true" />
              {firewall.kind === "working" ? "Waiting for Windows…" : "Allow Sendme in Firewall"}
            </button>
          </div>
          {firewall.kind === "done" && (
            <p role="status" className="mt-2 text-xs text-[var(--status-saved)]">
              {firewall.text}
            </p>
          )}
          {firewall.kind === "error" && (
            <p role="alert" className="mt-2 text-xs text-[var(--status-failed)]">
              {firewall.text}
            </p>
          )}
        </Step>

        <Step number={3} title="Private network">
          Windows lets phones in only on networks marked Private. Open the Wi-Fi settings, pick this network, and set it
          to Private.
          <div className="mt-2.5">
            <button
              type="button"
              onClick={() => openWifiSettings().catch((err: unknown) => setWifiError(String(err)))}
              className="h-9 px-3.5 rounded-2xl inline-flex items-center gap-1.5 text-sm font-semibold bg-[var(--surface-tile)] hover:bg-[var(--surface-tile-hover)] transition-colors"
            >
              <Wifi size={16} strokeWidth={1.75} aria-hidden="true" />
              Open Wi-Fi settings
            </button>
          </div>
          {wifiError && <p className="mt-2 text-xs text-[var(--status-failed)]">{wifiError}</p>}
        </Step>

        <Step number={4} title="Guest or public Wi-Fi">
          Networks in cafés, hotels and offices often stop devices from seeing each other. Use a home network, or turn
          on the phone's hotspot and connect the laptop to it.
        </Step>
      </ol>
    </div>
  );
}

function Step({ number, title, children }: { number: number; title: string; children: ReactNode }) {
  return (
    <li className="flex gap-3">
      <span
        className="h-6 w-6 shrink-0 rounded-full bg-[var(--surface-tile)] text-xs font-semibold tabular inline-flex items-center justify-center"
        aria-hidden="true"
      >
        {number}
      </span>
      <div className="min-w-0 text-[var(--text-secondary)] leading-relaxed">
        <h3 className="font-semibold text-[var(--text-primary)]">{title}</h3>
        <div className="mt-0.5">{children}</div>
      </div>
    </li>
  );
}
