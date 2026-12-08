// Talking to the Sendme receiver on the laptop (PRD §6).

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
  ) {
    super(message);
  }

  /** Worth trying again: the network blinked or the laptop hiccupped. */
  get retryable(): boolean {
    return this.status === 0 || this.status >= 500 || this.code === "connection_lost";
  }
}

export interface PairResult {
  key: string;
  laptopName: string;
}

export interface Hello {
  laptopName: string;
  version: string;
}

export interface ManifestFile {
  id: string;
  name: string;
  dir: string | null;
  size: number;
  lastModified: number;
}

export interface BatchCreated {
  batchId: string;
  folder: string;
  skip: string[];
  freeBytes: number | null;
}

export interface FilesAdded {
  skip: string[];
  freeBytes: number | null;
}

export interface UploadResult {
  status: "saved" | "skipped";
  path: string;
}

export interface BatchSummary {
  folder: string;
  saved: number;
  skipped: number;
  failed: number;
}

const NETWORK_MESSAGE =
  "Can't reach the laptop. Check that Sendme is open and both devices are on the same Wi-Fi.";

let accessKey = "";
let deviceName = "";

export function setCredentials(key: string, device: string): void {
  accessKey = key;
  deviceName = device;
}

function headers(json: boolean): Record<string, string> {
  const h: Record<string, string> = { "x-sendme-device": encodeURIComponent(deviceName) };
  if (accessKey) h["x-sendme-key"] = accessKey;
  if (json) h["content-type"] = "application/json";
  return h;
}

function errorFrom(status: number, text: string): ApiError {
  try {
    const data: unknown = JSON.parse(text);
    if (data && typeof data === "object" && "error" in data && "message" in data) {
      const { error, message } = data as { error: unknown; message: unknown };
      return new ApiError(status, String(error), String(message));
    }
  } catch {
    // Not JSON: fall through to a generic message.
  }
  return new ApiError(status, `http_${status}`, `The laptop answered with an error (${status}).`);
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, {
      method,
      headers: headers(body !== undefined),
      body: body === undefined ? undefined : JSON.stringify(body),
      cache: "no-store",
    });
  } catch {
    throw new ApiError(0, "network", NETWORK_MESSAGE);
  }
  const text = await response.text();
  if (!response.ok) throw errorFrom(response.status, text);
  return (text ? JSON.parse(text) : null) as T;
}

export const pair = (code: string) => request<PairResult>("POST", "/api/pair", { code, device: deviceName });
export const hello = () => request<Hello>("GET", "/api/hello");
export const createBatch = (album: string | null, files: ManifestFile[]) =>
  request<BatchCreated>("POST", "/api/batches", { device: deviceName, album, files });
export const addFiles = (batchId: string, files: ManifestFile[]) =>
  request<FilesAdded>("POST", `/api/batches/${encodeURIComponent(batchId)}/files`, { files });
export const finishBatch = (batchId: string) =>
  request<BatchSummary>("POST", `/api/batches/${encodeURIComponent(batchId)}/finish`, {});
export const cancelBatch = (batchId: string) =>
  request<null>("DELETE", `/api/batches/${encodeURIComponent(batchId)}`);

export interface Upload {
  done: Promise<UploadResult>;
  abort: () => void;
}

/**
 * PUT one file as the raw request body. XHR rather than fetch because only XHR
 * reports upload progress in Safari and Chrome on phones.
 */
export function uploadFile(batchId: string, fileId: string, file: File, onProgress: (sent: number) => void): Upload {
  const xhr = new XMLHttpRequest();
  const done = new Promise<UploadResult>((resolve, reject) => {
    xhr.open("PUT", `/api/batches/${encodeURIComponent(batchId)}/files/${encodeURIComponent(fileId)}`);
    xhr.setRequestHeader("x-sendme-key", accessKey);
    xhr.upload.onprogress = (event) => onProgress(event.loaded);
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) {
        try {
          resolve(JSON.parse(xhr.responseText) as UploadResult);
        } catch {
          reject(new ApiError(xhr.status, "bad_response", "The laptop sent an answer Sendme doesn't understand."));
        }
      } else {
        reject(errorFrom(xhr.status, xhr.responseText));
      }
    };
    xhr.onerror = () => reject(new ApiError(0, "network", NETWORK_MESSAGE));
    xhr.ontimeout = () => reject(new ApiError(0, "network", NETWORK_MESSAGE));
    xhr.onabort = () => reject(new ApiError(0, "aborted", "Cancelled."));
    xhr.send(file);
  });
  return { done, abort: () => xhr.abort() };
}
