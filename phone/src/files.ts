// Turning what the phone's picker returns into a send list.

export interface Picked {
  id: string;
  file: File;
  name: string;
  /** Subfolder inside the album. Always "" today: the picker gives no folder paths. */
  dir: string;
  kind: "photo" | "video";
}

export interface Selection {
  items: Picked[];
  /** Album name to prefill, e.g. when retrying a run. */
  album: string | null;
  /** Picked files that are not photos or videos. */
  ignored: number;
}

const PHOTO_EXT = new Set([
  "jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "avif", "bmp", "tif", "tiff", "dng", "raw", "cr2", "cr3",
  "nef", "arw", "orf", "rw2",
]);
const VIDEO_EXT = new Set(["mp4", "mov", "m4v", "3gp", "3g2", "mkv", "webm", "avi", "hevc", "mts", "m2ts"]);

function kindOf(file: File): Picked["kind"] | null {
  if (file.type.startsWith("image/")) return "photo";
  if (file.type.startsWith("video/")) return "video";
  // Android often leaves the type empty for HEIC and RAW files.
  const ext = file.name.split(".").pop()?.toLowerCase() ?? "";
  if (PHOTO_EXT.has(ext)) return "photo";
  if (VIDEO_EXT.has(ext)) return "video";
  return null;
}

export function fromFileList(list: FileList): Selection {
  let ignored = 0;
  const items: Picked[] = [];
  for (const file of Array.from(list)) {
    const kind = kindOf(file);
    if (!kind) {
      ignored += 1;
      continue;
    }
    items.push({ id: `f${items.length}`, file, name: file.name, dir: "", kind });
  }
  return { items, album: null, ignored };
}

export function totalBytes(items: Picked[]): number {
  return items.reduce((sum, item) => sum + item.file.size, 0);
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 100 ? value.toFixed(0) : value.toFixed(1)} ${units[unit]}`;
}

export function formatDuration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return "";
  if (seconds < 60) return "less than a minute";
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `about ${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return `about ${hours} h ${minutes % 60} min`;
}

export function plural(count: number, one: string, many: string): string {
  return `${count.toLocaleString()} ${count === 1 ? one : many}`;
}

/** "30 photos · 12 videos" */
export function describeKinds(items: Picked[]): string {
  const photos = items.filter((i) => i.kind === "photo").length;
  const videos = items.length - photos;
  const parts: string[] = [];
  if (photos) parts.push(plural(photos, "photo", "photos"));
  if (videos) parts.push(plural(videos, "video", "videos"));
  return parts.join(" · ");
}
