import { useState } from "react";
import { ChevronDown, CircleAlert, FolderOpen, Inbox } from "lucide-react";
import { openFolder } from "../lib/receiver";
import {
  formatBytes,
  formatWhen,
  isClearable,
  plural,
  summarise,
  type Batch,
  type BatchState,
  type BatchSummary,
  type FileRow,
} from "../lib/transfers";

interface TransfersCardProps {
  batches: Batch[];
  /** Ticks every few seconds so "Waiting for the phone" can appear. */
  now: number;
  saveRoot: string | null;
  onClearFinished: () => void;
}

/** Rows shown when a batch is expanded; thousands of rows would only slow the window. */
const MAX_LISTED_FILES = 300;

export function TransfersCard({ batches, now, saveRoot, onClearFinished }: TransfersCardProps) {
  const anySettled = batches.some((b) => isClearable(b, now));

  return (
    <section aria-labelledby="transfers-heading" className="bento-card rounded-[24px] flex flex-col min-h-0">
      <div className="flex items-center gap-3 min-h-8 px-6 pt-6 pb-2 box-content">
        <h2 id="transfers-heading" className="text-[17px] font-semibold">
          Transfers
        </h2>
        {anySettled && (
          <button
            type="button"
            onClick={onClearFinished}
            className="ml-auto h-8 px-3 rounded-full text-xs font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--surface-tile)] transition-colors"
          >
            Clear finished
          </button>
        )}
      </div>

      {batches.length === 0 ? (
        <EmptyState saveRoot={saveRoot} />
      ) : (
        <ol className="flex-1 min-h-0 overflow-y-auto sendme-scroll px-6 pb-4">
          {batches.map((batch) => (
            <BatchItem key={batch.id} batch={batch} summary={summarise(batch, now)} />
          ))}
        </ol>
      )}
    </section>
  );
}

function EmptyState({ saveRoot }: { saveRoot: string | null }) {
  return (
    <div className="flex-1 flex flex-col items-center justify-center text-center px-8 pb-10">
      <div className="h-12 w-12 rounded-2xl bg-[var(--surface-tile)] flex items-center justify-center">
        <Inbox size={20} strokeWidth={1.75} className="text-[var(--text-secondary)]" aria-hidden="true" />
      </div>
      <p className="mt-4 text-[15px] font-semibold">Nothing received yet</p>
      <p className="mt-1.5 max-w-[42ch] text-sm leading-relaxed text-[var(--text-secondary)]">
        Photos, videos and albums you send from your phone will show up here, grouped by album.
      </p>
      {saveRoot && (
        <p className="mt-4 text-xs text-[var(--text-muted)]">
          Saving to <span className="select-text text-[var(--text-secondary)]">{saveRoot}</span>
        </p>
      )}
    </div>
  );
}

const STATE_LABEL: Record<BatchState, string> = {
  receiving: "Receiving",
  waiting: "Waiting for the phone",
  saved: "Saved",
  failed: "Finished with errors",
  cancelled: "Cancelled on the phone",
};

const STATE_COLOUR: Record<BatchState, string> = {
  receiving: "var(--accent-solid)",
  waiting: "var(--status-warning)",
  saved: "var(--status-saved)",
  failed: "var(--status-failed)",
  cancelled: "var(--text-muted)",
};

function BatchItem({ batch, summary }: { batch: Batch; summary: BatchSummary }) {
  const [expanded, setExpanded] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);
  const { state } = summary;
  const percent = batch.totalBytes > 0 ? Math.round((summary.doneBytes / batch.totalBytes) * 100) : 100;
  const colour = STATE_COLOUR[state];
  const settled = state === "saved" || state === "failed" || state === "cancelled";
  const listId = `files-${batch.id}`;

  const open = () => {
    setOpenError(null);
    openFolder(batch.dir).catch((err: unknown) => setOpenError(String(err)));
  };

  return (
    <li
      className={`batch-enter border-t border-[var(--border-subtle)] first:border-t-0 py-4 ${
        state === "saved" ? "batch-settled" : ""
      }`}
    >
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <h3 className="text-[15px] font-semibold leading-snug truncate select-text" title={batch.folder}>
            {batch.folder}
          </h3>
          <p className="mt-1 flex flex-wrap items-center gap-x-1.5 text-xs font-medium text-[var(--text-secondary)]">
            <span className="inline-flex items-center gap-1.5" aria-live="polite" style={{ color: colour }}>
              <span className="h-1.5 w-1.5 rounded-full" style={{ background: colour }} aria-hidden="true" />
              {state === "failed" ? `${summary.failed} failed` : STATE_LABEL[state]}
            </span>
            <span aria-hidden="true">·</span>
            <span>{batch.device}</span>
            <span aria-hidden="true">·</span>
            <span className="tabular">
              {settled
                ? plural(batch.fileCount, "file", "files")
                : `${summary.doneFiles.toLocaleString()} of ${plural(batch.fileCount, "file", "files")}`}
            </span>
            <span aria-hidden="true">·</span>
            <span className="tabular">
              {settled ? formatBytes(batch.totalBytes) : `${formatBytes(summary.doneBytes)} of ${formatBytes(batch.totalBytes)}`}
            </span>
            {settled && batch.finishedAt && (
              <>
                <span aria-hidden="true">·</span>
                <span className="tabular">{formatWhen(batch.finishedAt)}</span>
              </>
            )}
          </p>
        </div>
        <button
          type="button"
          onClick={open}
          className="shrink-0 h-8 pl-2.5 pr-3 rounded-full inline-flex items-center gap-1.5 text-xs font-semibold bg-[var(--surface-tile)] text-[var(--text-primary)] hover:bg-[var(--surface-tile-hover)] transition-colors"
        >
          <FolderOpen size={14} strokeWidth={1.75} aria-hidden="true" />
          Open folder
        </button>
      </div>

      {!settled && (
        <div className="mt-3 flex items-center gap-3">
          <ProgressBar value={percent} colour={colour} label={`${batch.folder}: ${percent}% received`} />
          <span className="w-10 text-right text-xs font-semibold tabular">{percent}%</span>
        </div>
      )}

      {summary.active.length > 0 && (
        <ul className="mt-2 space-y-1">
          {summary.active.map((row) => (
            <ActiveRow key={row.id} row={row} />
          ))}
        </ul>
      )}

      {settled && <SettledLine batch={batch} summary={summary} />}

      {summary.failedRows.length > 0 && (
        <ul className="mt-2 space-y-1">
          {summary.failedRows.map((row) => (
            <li key={row.id} className="flex items-start gap-2 text-xs text-[var(--status-failed)]">
              <CircleAlert size={14} strokeWidth={1.75} className="mt-px shrink-0" aria-hidden="true" />
              <span className="min-w-0">
                <span className="font-semibold">{row.name}</span>
                {row.reason ? ` · ${row.reason}` : ""}
              </span>
            </li>
          ))}
        </ul>
      )}

      {openError && <p className="mt-2 text-xs text-[var(--status-failed)]">{openError}</p>}

      {batch.order.length > 0 && (
        <>
          <button
            type="button"
            onClick={() => setExpanded((e) => !e)}
            aria-expanded={expanded}
            aria-controls={listId}
            className="mt-2 -ml-1 h-7 px-1 rounded-md inline-flex items-center gap-1 text-xs font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
          >
            <ChevronDown
              size={14}
              strokeWidth={1.75}
              className={`transition-transform ${expanded ? "rotate-180" : ""}`}
              aria-hidden="true"
            />
            {expanded ? "Hide files" : "Show files"}
          </button>
          {expanded && <FileList id={listId} batch={batch} />}
        </>
      )}
    </li>
  );
}

function SettledLine({ batch, summary }: { batch: Batch; summary: BatchSummary }) {
  const parts: string[] = [];
  if (summary.saved > 0) parts.push(`${plural(summary.saved, "file", "files")} saved`);
  if (summary.skipped > 0) parts.push(`${summary.skipped.toLocaleString()} already on the laptop`);
  if (batch.cancelled) {
    const notSent = batch.fileCount - summary.doneFiles;
    if (notSent > 0) parts.push(`${notSent.toLocaleString()} not sent`);
  }
  if (parts.length === 0) return null;
  return <p className="mt-2 text-xs text-[var(--text-secondary)] tabular">{parts.join(" · ")}</p>;
}

function ActiveRow({ row }: { row: FileRow }) {
  const percent = row.size > 0 ? Math.round((row.received / row.size) * 100) : 0;
  return (
    <li className="flex items-center gap-3 text-xs text-[var(--text-secondary)]">
      <span className="min-w-0 flex-1 truncate" title={row.name}>
        {row.name}
      </span>
      <span className="tabular shrink-0">
        {formatBytes(row.received)} of {formatBytes(row.size)}
      </span>
      <span className="w-20 shrink-0">
        <ProgressBar value={percent} colour="var(--accent-solid)" label={`${row.name}: ${percent}%`} thin />
      </span>
    </li>
  );
}

const ROW_STATUS: Record<FileRow["status"], { text: string; colour: string }> = {
  receiving: { text: "Receiving", colour: "var(--accent-solid)" },
  saved: { text: "Saved", colour: "var(--status-saved)" },
  skipped: { text: "Already there", colour: "var(--text-muted)" },
  failed: { text: "Failed", colour: "var(--status-failed)" },
};

function FileList({ id, batch }: { id: string; batch: Batch }) {
  const ids = batch.order.slice(0, MAX_LISTED_FILES);
  const hidden = batch.order.length - ids.length;
  return (
    <div id={id} className="mt-1 rounded-2xl bg-[var(--surface-subtle)] px-3 py-2">
      <ul className="divide-y divide-[var(--border-subtle)]">
        {ids.map((fileId) => {
          const row = batch.files[fileId];
          const status = ROW_STATUS[row.status];
          return (
            <li key={fileId} className="flex items-center gap-3 py-1.5 text-xs">
              <span className="min-w-0 flex-1 truncate select-text" title={row.name}>
                {row.name}
              </span>
              <span className="tabular shrink-0 text-[var(--text-muted)]">{formatBytes(row.size)}</span>
              <span className="w-24 shrink-0 text-right font-medium" style={{ color: status.colour }}>
                {status.text}
              </span>
            </li>
          );
        })}
      </ul>
      {(hidden > 0 || batch.skipCount > 0) && (
        <p className="pt-2 pb-1 text-xs text-[var(--text-muted)]">
          {[
            hidden > 0 ? `${hidden.toLocaleString()} more not listed` : "",
            batch.skipCount > 0 ? `${batch.skipCount.toLocaleString()} already on the laptop, not sent again` : "",
          ]
            .filter(Boolean)
            .join(" · ")}
        </p>
      )}
    </div>
  );
}

function ProgressBar({ value, colour, label, thin }: { value: number; colour: string; label: string; thin?: boolean }) {
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value}
      className={`flex-1 w-full overflow-hidden rounded-full bg-[var(--surface-tile)] ${thin ? "h-1" : "h-1.5"}`}
    >
      <div className="progress-fill h-full rounded-full" style={{ width: `${value}%`, background: colour }} />
    </div>
  );
}
