import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, Monitor, Moon, Sun } from "lucide-react";
import {
  applyThemeToPage,
  openFolder,
  setSaveRoot,
  setTheme,
  type Settings,
  type Theme,
} from "../lib/receiver";

interface SettingsPanelProps {
  settings: Settings;
  version: string | null;
  onChange: (settings: Settings) => void;
  onClose: () => void;
  onHelp: () => void;
}

const THEMES: { value: Theme; label: string; icon: typeof Sun }[] = [
  { value: "system", label: "System", icon: Monitor },
  { value: "light", label: "Light", icon: Sun },
  { value: "dark", label: "Dark", icon: Moon },
];

/** Settings, anchored under the gear button. Escape or a click outside closes it. */
export function SettingsPanel({ settings, version, onChange, onClose, onHelp }: SettingsPanelProps) {
  const panel = useRef<HTMLDivElement>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    panel.current?.querySelector<HTMLElement>("button")?.focus();
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    const onPointer = (event: PointerEvent) => {
      const target = event.target as Node;
      if (panel.current && !panel.current.contains(target) && !(target as Element).closest?.("[data-settings-toggle]")) {
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointerdown", onPointer);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointerdown", onPointer);
    };
  }, [onClose]);

  const chooseFolder = async () => {
    setError(null);
    const picked = await open({
      directory: true,
      defaultPath: settings.saveRoot,
      title: "Choose where Sendme saves photos and videos",
    }).catch(() => null);
    if (typeof picked !== "string") return;
    setBusy(true);
    try {
      onChange(await setSaveRoot(picked));
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const chooseTheme = async (theme: Theme) => {
    setError(null);
    applyThemeToPage(theme);
    try {
      onChange(await setTheme(theme));
    } catch (err) {
      applyThemeToPage(settings.theme);
      setError(String(err));
    }
  };

  return (
    <div
      ref={panel}
      role="dialog"
      aria-label="Settings"
      className="settings-panel absolute right-5 top-[60px] z-20 w-[380px] rounded-[24px] bg-[var(--surface-card)] border border-[var(--border-subtle)] p-5"
    >
      <h2 className="text-[17px] font-semibold">Settings</h2>

      <section className="mt-5" aria-labelledby="save-folder-label">
        <h3 id="save-folder-label" className="text-xs font-semibold text-[var(--text-secondary)]">
          Save folder
        </h3>
        <p className="mt-1.5 text-sm break-all select-text">{settings.saveRoot}</p>
        <p className="mt-1 text-xs text-[var(--text-muted)]">
          Each album gets its own folder here. Albums already received stay where they are.
        </p>
        <div className="mt-3 flex gap-2">
          <button
            type="button"
            onClick={() => void chooseFolder()}
            disabled={busy}
            className="h-9 px-4 rounded-2xl text-sm font-semibold bg-[var(--accent-solid)] text-[var(--accent-solid-text)] hover:bg-[var(--accent-solid-hover)] disabled:opacity-60 transition-colors"
          >
            {busy ? "Changing…" : "Change folder"}
          </button>
          <button
            type="button"
            onClick={() => openFolder(settings.saveRoot).catch((err: unknown) => setError(String(err)))}
            className="h-9 px-3.5 rounded-2xl inline-flex items-center gap-1.5 text-sm font-semibold bg-[var(--surface-tile)] hover:bg-[var(--surface-tile-hover)] transition-colors"
          >
            <FolderOpen size={16} strokeWidth={1.75} aria-hidden="true" />
            Open
          </button>
        </div>
      </section>

      <section className="mt-6" aria-labelledby="theme-label">
        <h3 id="theme-label" className="text-xs font-semibold text-[var(--text-secondary)]">
          Theme
        </h3>
        <div role="radiogroup" aria-labelledby="theme-label" className="mt-2 grid grid-cols-3 gap-1 p-1 rounded-2xl bg-[var(--surface-tile)]">
          {THEMES.map(({ value, label, icon: Icon }) => {
            const active = settings.theme === value;
            return (
              <button
                key={value}
                type="button"
                role="radio"
                aria-checked={active}
                onClick={() => void chooseTheme(value)}
                className={`h-9 rounded-xl inline-flex items-center justify-center gap-1.5 text-sm font-semibold transition-colors ${
                  active
                    ? "bg-[var(--surface-card)] text-[var(--text-primary)] shadow-[var(--shadow-card)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                <Icon size={15} strokeWidth={1.75} aria-hidden="true" />
                {label}
              </button>
            );
          })}
        </div>
      </section>

      {error && (
        <p role="alert" className="mt-4 text-xs text-[var(--status-failed)]">
          {error}
        </p>
      )}

      <div className="mt-6 pt-4 border-t border-[var(--border-subtle)] flex items-center gap-3 text-xs">
        <span className="text-[var(--text-muted)] tabular">
          Receiving on port {settings.port}
          {version ? ` · Sendme ${version}` : ""}
        </span>
        <button
          type="button"
          data-help-toggle
          onClick={onHelp}
          className="ml-auto font-semibold text-[var(--accent-solid)] underline-offset-4 hover:underline"
        >
          Phone can't connect?
        </button>
      </div>
    </div>
  );
}
