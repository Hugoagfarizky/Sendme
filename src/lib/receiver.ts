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
      fileCount: number;
      totalBytes: number;
      skipCount: number;
    }
  | { type: "file:progress"; batchId: string; fileId: string; name: string; received: number; size: number }
  | { type: "file:done"; batchId: string; fileId: string; status: "saved" | "skipped"; path: string; size: number }
  | { type: "file:failed"; batchId: string; fileId: string; reason: string }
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
