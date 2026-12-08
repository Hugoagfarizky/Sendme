// Turning receiver events into the batches the Transfers card shows.

import type { HistoryEntry, ReceiverEvent } from "./receiver";

export type FileStatus = "receiving" | "saved" | "skipped" | "failed";

export interface FileRow {
  id: string;
  name: string;
  size: number;
  received: number;
  status: FileStatus;
  reason?: string;
}

export interface Batch {
  id: string;
  device: string;
  /** Album folder name. */
  folder: string;
  /** Absolute path of the album folder. */
  dir: string;
  fileCount: number;
  totalBytes: number;
  /** Already on the laptop before anything was sent. */
  skipCount: number;
  skipBytes: number;
  /** Files the receiver has reported on, in arrival order. */
  files: Record<string, FileRow>;
  order: string[];
  startedAt: number;
  lastEventAt: number;
  finished: boolean;
  cancelled: boolean;
  finishedAt?: number;
  /** Final counts for batches loaded from history, which have no file rows. */
  counts?: { saved: number; skipped: number; failed: number };
}

export function fromHistory(entry: HistoryEntry): Batch {
  return {
    id: entry.id,
    device: entry.device,
    folder: entry.folder,
    dir: entry.dir,
    fileCount: entry.fileCount,
    totalBytes: entry.totalBytes,
    skipCount: 0,
    skipBytes: 0,
    files: {},
    order: [],
    startedAt: entry.finishedAt,
    lastEventAt: entry.finishedAt,
    finished: !entry.cancelled,
    cancelled: entry.cancelled,
    finishedAt: entry.finishedAt,
    counts: { saved: entry.saved, skipped: entry.skipped, failed: entry.failed },
  };
}

/** Newest first. Older batches drop off the list (history comes in M4). */
export const MAX_BATCHES = 50;
/** No word from the phone for this long: it was probably closed or locked. */
export const IDLE_AFTER_MS = 30_000;

export type BatchState = "receiving" | "waiting" | "saved" | "failed" | "cancelled";

export interface BatchSummary {
  state: BatchState;
  saved: number;
  skipped: number;
  failed: number;
  /** Files finished one way or another, including pre-skipped ones. */
  doneFiles: number;
  doneBytes: number;
  active: FileRow[];
  failedRows: FileRow[];
}

export function summarise(batch: Batch, now: number): BatchSummary {
  if (batch.counts) {
    const { saved, skipped, failed } = batch.counts;
    return {
      state: batch.cancelled ? "cancelled" : failed > 0 ? "failed" : "saved",
      saved,
      skipped,
      failed,
      doneFiles: saved + skipped + failed,
      doneBytes: batch.totalBytes,
      active: [],
      failedRows: [],
    };
  }
  let saved = 0;
  let skipped = batch.skipCount;
  let failed = 0;
  let doneBytes = batch.skipBytes;
  const active: FileRow[] = [];
  const failedRows: FileRow[] = [];
  for (const id of batch.order) {
    const row = batch.files[id];
    if (row.status === "saved") {
      saved += 1;
      doneBytes += row.size;
    } else if (row.status === "skipped") {
      skipped += 1;
      doneBytes += row.size;
    } else if (row.status === "failed") {
      failed += 1;
      failedRows.push(row);
    } else {
      doneBytes += row.received;
      active.push(row);
    }
  }

  let state: BatchState;
  if (batch.cancelled) state = "cancelled";
  else if (batch.finished) state = failed > 0 ? "failed" : "saved";
  else if (now - batch.lastEventAt > IDLE_AFTER_MS) state = "waiting";
  else state = "receiving";

  return {
    state,
    saved,
    skipped,
    failed,
    doneFiles: saved + skipped + failed,
    doneBytes: Math.min(doneBytes, batch.totalBytes),
    active,
    failedRows,
  };
}

function baseName(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

function withFile(batch: Batch, id: string, update: (row: FileRow) => FileRow, now: number): Batch {
  const existing = batch.files[id];
  const row = update(existing ?? { id, name: "", size: 0, received: 0, status: "receiving" });
  return {
    ...batch,
    files: { ...batch.files, [id]: row },
    order: existing ? batch.order : [...batch.order, id],
    lastEventAt: now,
  };
}

/** Apply one receiver event. Unrelated events return the same array. */
export function reduceBatches(batches: Batch[], event: ReceiverEvent, now = Date.now()): Batch[] {
  if (event.type === "batch:started") {
    const batch: Batch = {
      id: event.batchId,
      device: event.device,
      folder: event.folder,
      dir: event.dir,
      fileCount: event.fileCount,
      totalBytes: event.totalBytes,
      skipCount: event.skipCount,
      skipBytes: event.skipBytes,
      files: {},
      order: [],
      startedAt: now,
      lastEventAt: now,
      finished: false,
      cancelled: false,
    };
    return [batch, ...batches.filter((b) => b.id !== batch.id)].slice(0, MAX_BATCHES);
  }

  if (!("batchId" in event)) return batches;
  const index = batches.findIndex((b) => b.id === event.batchId);
  if (index === -1) return batches;
  const batch = batches[index];
  let next: Batch;

  switch (event.type) {
    case "batch:grown":
      // "Send more" on the phone: same album, bigger totals.
      next = {
        ...batch,
        fileCount: batch.fileCount + event.addedFiles,
        totalBytes: batch.totalBytes + event.addedBytes,
        skipCount: batch.skipCount + event.skipCount,
        skipBytes: batch.skipBytes + event.skipBytes,
        lastEventAt: now,
      };
      break;
    case "file:progress":
      next = withFile(
        batch,
        event.fileId,
        (row) => ({ ...row, name: event.name, size: event.size, received: event.received, status: "receiving" }),
        now,
      );
      break;
    case "file:done":
      next = withFile(
        batch,
        event.fileId,
        (row) => ({
          ...row,
          name: row.name || baseName(event.path),
          size: event.size,
          received: event.size,
          status: event.status,
          reason: undefined,
        }),
        now,
      );
      break;
    case "file:failed":
      next = withFile(
        batch,
        event.fileId,
        (row) => ({ ...row, name: event.name, size: event.size, status: "failed", reason: event.reason }),
        now,
      );
      break;
    case "batch:finished":
      next = { ...batch, finished: true, lastEventAt: now, finishedAt: now };
      break;
    case "batch:cancelled":
      next = { ...batch, cancelled: true, lastEventAt: now, finishedAt: now };
      break;
    default:
      return batches;
  }

  const copy = batches.slice();
  copy[index] = next;
  return copy;
}

/** Finished, cancelled, or stalled long enough that the phone has probably gone. */
export function isClearable(batch: Batch, now: number): boolean {
  return batch.finished || batch.cancelled || now - batch.lastEventAt > IDLE_AFTER_MS;
}

/** "3:41 PM" today, "8 Dec, 3:41 PM" on other days. */
export function formatWhen(ms: number, now = Date.now()): string {
  const date = new Date(ms);
  const time = date.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
  if (date.toDateString() === new Date(now).toDateString()) return time;
  const day = date.toLocaleDateString(undefined, { day: "numeric", month: "short" });
  return `${day}, ${time}`;
}

const UNITS = ["B", "KB", "MB", "GB", "TB"];

export function formatBytes(bytes: number): string {
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${value.toFixed(digits)} ${UNITS[unit]}`;
}

export function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString()} ${count === 1 ? one : many}`;
}
