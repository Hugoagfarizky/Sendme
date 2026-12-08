import "./style.css";
import {
  ApiError,
  cancelBatch,
  createBatch,
  finishBatch,
  hello,
  pair,
  setCredentials,
  uploadFile,
  type Upload,
} from "./api";
import {
  describeKinds,
  formatBytes,
  formatDuration,
  fromFileList,
  plural,
  totalBytes,
  type Picked,
  type Selection,
} from "./files";
import { icon, logo } from "./icons";

const KEY_STORE = "sendme.key";
const DEVICE_STORE = "sendme.device";
const HINT_STORE = "sendme.homeHintDismissed";
const PARALLEL_UPLOADS = 2;
const RETRY_DELAYS_MS = [1500, 4000];

const app = document.getElementById("app") as HTMLElement;
// No `accept` filter, so phones open their file manager instead of the gallery.
const pickBrowse = document.getElementById("pick-browse") as HTMLInputElement;

const ua = navigator.userAgent;
const isIOS = /iPad|iPhone|iPod/.test(ua) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
const isStandalone =
  window.matchMedia("(display-mode: standalone)").matches ||
  (navigator as Navigator & { standalone?: boolean }).standalone === true;

let accessKey = "";
let device = "";
let laptopName = "your laptop";
let selection: Selection | null = null;
let activeRun: Run | null = null;

/** An album waiting for the one being sent to finish (Send more). */
interface QueuedSend {
  items: Picked[];
  album: string | null;
}
/** Everything sent since the person started from the home screen; the done screen sums it up. */
let session: { done: Run[]; queue: QueuedSend[] } = { done: [], queue: [] };
/** True while the picker is open for Send more. */
let pickingMore = false;
/** Files picked with Send more, waiting for their album name. */
let nextSelection: Selection | null = null;

// ------------------------------------------------------------------ helpers

function escape(text: string): string {
  return text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
}

function $(selector: string): HTMLElement {
  return app.querySelector(selector) as HTMLElement;
}

function defaultDevice(): string {
  if (/iPad/.test(ua)) return "iPad";
  if (isIOS) return "iPhone";
  if (/Android/.test(ua)) return "Android phone";
  return "Phone";
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function asApiError(error: unknown): ApiError {
  return error instanceof ApiError ? error : new ApiError(0, "unknown", "Something went wrong.");
}

function today(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

function saveKey(key: string): void {
  accessKey = key;
  localStorage.setItem(KEY_STORE, key);
  setCredentials(accessKey, device);
  // Keep the key in the address so "Add to Home Screen" on iPhone, which
  // doesn't share Safari's storage, still opens a paired page.
  if (new URLSearchParams(location.search).get("k") !== key) {
    history.replaceState(null, "", `/?k=${encodeURIComponent(key)}`);
  }
}

function forgetKey(): void {
  accessKey = "";
  localStorage.removeItem(KEY_STORE);
  setCredentials("", device);
  history.replaceState(null, "", "/");
}

/** Page frame: brand bar, the screen, and an optional bottom action bar. */
function frame(content: string, footer = ""): string {
  const chip =
    accessKey && laptopName
      ? `<span class="laptop-chip">${icon("laptop", 16)}<span>${escape(laptopName)}</span></span>`
      : "";
  return `
    <header class="topbar">${logo(28)}<span class="brand">Sendme</span>${chip}</header>
    <section class="screen">${content}</section>
    ${footer ? `<footer class="actions"><div class="actions-inner">${footer}</div></footer>` : ""}`;
}

function show(content: string, footer = ""): void {
  app.innerHTML = frame(content, footer);
  app.classList.toggle("has-actions", Boolean(footer));
  window.scrollTo(0, 0);
}

// ------------------------------------------------------------------ screens

function renderLoading(): void {
  show(`<div class="center"><div class="spinner" role="status" aria-label="Connecting"></div></div>`);
}

function renderUnreachable(error: ApiError): void {
  show(
    `<div class="status-icon warn">${icon("alert", 28)}</div>
     <h1>Can't reach the laptop</h1>
     <p class="lead">${escape(error.message)}</p>
     <p class="hint">If the laptop moved to another Wi-Fi network, scan its QR code again.</p>`,
    `<button class="btn primary" id="retry-connect" type="button">Try again</button>`,
  );
  $("#retry-connect").addEventListener("click", () => void boot());
}

function renderConnect(message = ""): void {
  show(
    `<h1>Connect to your laptop</h1>
     <p class="lead">Type the 6-digit code shown in Sendme on your laptop.</p>
     ${message ? `<p class="notice">${escape(message)}</p>` : ""}
     <form id="pair-form" class="stack" novalidate>
       <label class="field">
         <span>Code</span>
         <input id="code" class="code-input" inputmode="numeric" autocomplete="one-time-code"
                maxlength="7" placeholder="000 000" aria-describedby="pair-error" />
       </label>
       <p id="pair-error" class="error" role="alert" hidden></p>
       <button class="btn primary" id="pair-submit" type="submit">Connect</button>
     </form>
     <p class="hint">Or scan the QR code on the laptop with your phone's camera.</p>`,
  );
  const input = $("#code") as HTMLInputElement;
  const errorLine = $("#pair-error");
  const submit = $("#pair-submit") as HTMLButtonElement;
  input.focus();
  $("#pair-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const code = input.value.replace(/\D/g, "");
    if (code.length !== 6) {
      errorLine.textContent = "The code has 6 digits.";
      errorLine.hidden = false;
      return;
    }
    submit.disabled = true;
    submit.textContent = "Connecting…";
    try {
      const result = await pair(code);
      laptopName = result.laptopName;
      saveKey(result.key);
      renderHome();
    } catch (error) {
      errorLine.textContent = asApiError(error).message;
      errorLine.hidden = false;
      submit.disabled = false;
      submit.textContent = "Connect";
      input.select();
    }
  });
}

function homeHint(): string {
  if (isStandalone || localStorage.getItem(HINT_STORE)) return "";
  const how = isIOS
    ? `Tap ${icon("share", 16)} <strong>Share</strong>, then <strong>Add to Home Screen</strong>.`
    : `Open the browser menu, then <strong>Add to Home screen</strong>.`;
  return `
    <aside class="tip">
      <span class="tip-icon">${icon("plusSquare", 20)}</span>
      <p><strong>Skip scanning next time.</strong> ${how} The icon keeps working while the laptop stays on the same Wi-Fi.</p>
      <button class="icon-button" id="dismiss-tip" type="button" aria-label="Hide this tip">${icon("x", 18)}</button>
    </aside>`;
}

function renderHome(message = ""): void {
  session = { done: [], queue: [] };
  nextSelection = null;
  show(
    `<h1>Send to <span class="nowrap">${escape(laptopName)}</span></h1>
     ${message ? `<p class="notice">${escape(message)}</p>` : `<p class="lead">Full quality, original dates. Nothing goes through the internet.</p>`}
     <div class="choices">
       <button class="choice" id="choose-browse" type="button">
         <span class="choice-icon">${icon("fileSearch", 24)}</span>
         <span><span class="choice-title">From Files</span>
         <span class="choice-text">Pick photos and videos from any folder on the phone.</span></span>
         <span class="choice-chevron">${icon("chevron", 20)}</span>
       </button>
     </div>
     <p class="hint">Sending a whole album? Open its folder (like DCIM/Camera), select all, then name the album on the next screen.</p>
     <div class="device-row" id="device-row">
       <span>Sending as <strong>${escape(device)}</strong></span>
       <button class="link" id="rename" type="button">${icon("pencil", 14)} Change</button>
     </div>
     ${homeHint()}`,
  );

  $("#choose-browse").addEventListener("click", () => pickBrowse.click());
  $("#rename").addEventListener("click", renderRename);
  app.querySelector("#dismiss-tip")?.addEventListener("click", () => {
    localStorage.setItem(HINT_STORE, "1");
    app.querySelector(".tip")?.remove();
  });
}

function renderRename(): void {
  const row = $("#device-row");
  row.innerHTML = `
    <form id="rename-form" class="rename">
      <label class="field"><span>This phone's name</span>
        <input id="device-name" maxlength="60" value="${escape(device)}" autocomplete="off" /></label>
      <button class="btn secondary small" type="submit">Save</button>
    </form>`;
  const input = $("#device-name") as HTMLInputElement;
  input.select();
  $("#rename-form").addEventListener("submit", (event) => {
    event.preventDefault();
    device = input.value.trim() || defaultDevice();
    localStorage.setItem(DEVICE_STORE, device);
    setCredentials(accessKey, device);
    renderHome();
  });
}

function onPicked(input: HTMLInputElement): void {
  if (!input.files || input.files.length === 0) return;
  const picked = fromFileList(input.files);
  input.value = "";
  if (pickingMore) {
    pickingMore = false;
    if (picked.items.length > 0) {
      nextSelection = picked;
      return renderNextReview();
    }
    if (activeRun) {
      activeRun.notice = "There are no photos or videos in that selection.";
      return renderSending();
    }
    return;
  }
  selection = picked;
  if (selection.items.length === 0) {
    renderHome("There are no photos or videos in that selection.");
    return;
  }
  renderReview();
}

function folderHint(album: string): string {
  return album.trim()
    ? `Saved in a folder called “${escape(album.trim())}” on the laptop.`
    : `Saved in a folder called “${escape(device)} ${today()}” on the laptop.`;
}

function renderReview(error = ""): void {
  if (!selection) return renderHome();
  const { items, album, ignored } = selection;
  const albumValue = album ?? "";
  show(
    `<h1>Ready to send</h1>
     <div class="summary">
       <p class="summary-count">${items.length.toLocaleString()}</p>
       <p class="summary-text">${describeKinds(items)} · ${formatBytes(totalBytes(items))}</p>
     </div>
     <label class="field">
       <span>Album name</span>
       <input id="album" maxlength="80" autocomplete="off" value="${escape(albumValue)}"
              placeholder="Optional, e.g. Bali 2026" />
     </label>
     <p class="hint" id="album-hint">${folderHint(albumValue)}</p>
     ${ignored ? `<p class="hint">${plural(ignored, "file", "files")} you picked ${ignored === 1 ? "isn't a photo or video" : "aren't photos or videos"} and will stay on the phone.</p>` : ""}
     ${error ? `<p class="error" role="alert">${escape(error)}</p>` : ""}`,
    `<button class="btn primary" id="send" type="button">Send ${plural(items.length, "file", "files")}</button>
     <button class="btn ghost" id="change" type="button">Choose different files</button>`,
  );
  const albumInput = $("#album") as HTMLInputElement;
  albumInput.addEventListener("input", () => {
    $("#album-hint").innerHTML = folderHint(albumInput.value);
  });
  $("#change").addEventListener("click", () => renderHome());
  $("#send").addEventListener("click", () => {
    const name = albumInput.value.trim();
    void sendItems(items, name || null);
  });
}

/** Send more: name the next album. It goes out in its own folder after the current one. */
function renderNextReview(error = ""): void {
  if (!nextSelection) return activeRun ? renderSending() : renderDone();
  const { items, ignored } = nextSelection;
  const queued = activeRun !== null;
  show(
    `<h1>Next album</h1>
     <p class="lead">${queued ? "These go to the laptop in their own folder, right after the album being sent now." : "These go to the laptop in their own folder."}</p>
     <div class="summary">
       <p class="summary-count">${items.length.toLocaleString()}</p>
       <p class="summary-text">${describeKinds(items)} · ${formatBytes(totalBytes(items))}</p>
     </div>
     <label class="field">
       <span>Album name</span>
       <input id="album" maxlength="80" autocomplete="off" placeholder="For example: Bali 2026" />
     </label>
     <p class="hint" id="album-hint">Give it a name so it gets its own folder on the laptop.</p>
     ${ignored ? `<p class="hint">${plural(ignored, "file", "files")} you picked ${ignored === 1 ? "isn't a photo or video" : "aren't photos or videos"} and will stay on the phone.</p>` : ""}
     ${error ? `<p class="error" role="alert">${escape(error)}</p>` : ""}`,
    `<button class="btn primary" id="queue" type="button">${queued ? "Add to queue" : `Send ${plural(items.length, "file", "files")}`}</button>
     <button class="btn ghost" id="back" type="button">${queued ? "Back to sending" : "Don't send these"}</button>`,
  );
  const albumInput = $("#album") as HTMLInputElement;
  albumInput.focus();
  albumInput.addEventListener("input", () => {
    const name = albumInput.value.trim();
    $("#album-hint").innerHTML = name
      ? folderHint(name)
      : "Give it a name so it gets its own folder on the laptop.";
  });
  $("#queue").addEventListener("click", () => {
    const album = albumInput.value.trim();
    if (!album) return renderNextReview("Type a name for this album.");
    nextSelection = null;
    if (activeRun) {
      session.queue.push({ items, album });
      activeRun.notice = `“${album}” is next in line.`;
      renderSending();
    } else {
      void sendItems(items, album);
    }
  });
  $("#back").addEventListener("click", () => {
    nextSelection = null;
    if (activeRun) renderSending();
    else renderDone();
  });
}

// ------------------------------------------------------------------ sending

interface Run {
  batchId: string;
  album: string | null;
  folder: string;
  cancelled: boolean;
  fatal: ApiError | null;
  /** One-line message under the progress, e.g. which album is next. */
  notice: string;
  uploads: Map<string, Upload>;
  totalFiles: number;
  totalBytes: number;
  finishedFiles: number;
  finishedBytes: number;
  inFlight: Map<string, { name: string; sent: number; size: number }>;
  saved: number;
  skipped: number;
  failed: Picked[];
  lastError: string;
  samples: Array<[number, number]>;
  frame: number;
  wakeLock: { release: () => Promise<void> } | null;
}

function sentBytes(run: Run): number {
  let sum = run.finishedBytes;
  run.inFlight.forEach((f) => (sum += f.sent));
  return sum;
}

function renderSending(): void {
  const run = activeRun;
  if (!run) return;
  const upNext = session.queue
    .map(
      (send) => `<li><span class="file-name">${escape(send.album ?? `${device} ${today()}`)}</span>
        <span class="file-size">${plural(send.items.length, "file", "files")}</span></li>`,
    )
    .join("");
  show(
    `<div class="progress-card">
       <p class="progress-label">Sending “${escape(run.folder)}”</p>
       <p class="progress-percent"><span id="pct">0</span><span class="unit">%</span></p>
       <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0" id="bar">
         <div class="bar-fill" id="bar-fill"></div>
       </div>
       <p class="progress-detail" id="detail">Getting ready…</p>
       <p class="progress-notice" id="notice" aria-live="polite">${escape(run.notice)}</p>
     </div>
     <ul class="file-list" id="active-files" aria-label="Sending now"></ul>
     ${upNext ? `<h2 class="list-title">Up next</h2><ul class="file-list queued" aria-label="Up next">${upNext}</ul>` : ""}
     <p class="hint">Keep this screen open until sending finishes.</p>`,
    `<button class="btn secondary" id="send-more" type="button">${icon("plus", 20)} Send more</button>
     <button class="btn ghost" id="cancel" type="button">Cancel</button>`,
  );
  $("#send-more").addEventListener("click", () => {
    pickingMore = true;
    pickBrowse.click();
  });
  $("#cancel").addEventListener("click", () => void cancelRun());
  paintProgress();
}

function paintProgress(): void {
  const run = activeRun;
  if (!run) return;
  run.frame = 0;
  const sent = sentBytes(run);
  const pct = run.totalBytes > 0 ? Math.min(100, Math.floor((sent / run.totalBytes) * 100)) : 100;

  const now = performance.now();
  run.samples.push([now, sent]);
  while (run.samples.length > 2 && now - run.samples[0][0] > 5000) run.samples.shift();
  const [t0, b0] = run.samples[0];
  const speed = now - t0 > 500 ? ((sent - b0) / (now - t0)) * 1000 : 0;
  const left = speed > 0 ? (run.totalBytes - sent) / speed : NaN;

  const pctEl = app.querySelector("#pct");
  if (!pctEl) return;
  pctEl.textContent = String(pct);
  $("#bar-fill").style.width = `${pct}%`;
  $("#bar").setAttribute("aria-valuenow", String(pct));

  const parts = [
    `${Math.min(run.finishedFiles + 1, run.totalFiles).toLocaleString()} of ${run.totalFiles.toLocaleString()}`,
    `${formatBytes(sent)} of ${formatBytes(run.totalBytes)}`,
  ];
  if (speed > 0) parts.push(`${formatBytes(speed)}/s`);
  if (Number.isFinite(left)) parts.push(`${formatDuration(left)} left`);
  if (run.skipped) parts.push(`${run.skipped.toLocaleString()} already on the laptop`);
  $("#detail").textContent = parts.join(" · ");
  $("#notice").textContent = run.notice;

  $("#active-files").innerHTML = Array.from(run.inFlight.values())
    .map((f) => {
      const p = f.size ? Math.floor((f.sent / f.size) * 100) : 100;
      return `<li><span class="file-name">${escape(f.name)}</span>
        <span class="file-size">${formatBytes(f.size)}</span>
        <span class="mini-bar"><span style="width:${p}%"></span></span></li>`;
    })
    .join("");
}

function schedulePaint(): void {
  if (activeRun && !activeRun.frame) activeRun.frame = requestAnimationFrame(paintProgress);
}

async function sendItems(items: Picked[], album: string | null): Promise<void> {
  const sendButton = app.querySelector<HTMLButtonElement>("#send");
  if (sendButton) {
    sendButton.disabled = true;
    sendButton.textContent = "Starting…";
  }

  let created;
  try {
    created = await createBatch(
      album,
      items.map((item) => ({
        id: item.id,
        name: item.name,
        dir: item.dir || null,
        size: item.file.size,
        lastModified: item.file.lastModified,
      })),
    );
  } catch (error) {
    const err = asApiError(error);
    if (err.status === 401) {
      forgetKey();
      return renderConnect("The laptop's code has changed. Enter the new code to reconnect.");
    }
    selection = { items, album, ignored: 0 };
    return renderReview(err.message);
  }

  const skip = new Set(created.skip);
  const queue = items.filter((item) => !skip.has(item.id));
  const run: Run = {
    batchId: created.batchId,
    album,
    folder: created.folder,
    cancelled: false,
    fatal: null,
    notice: "",
    uploads: new Map(),
    totalFiles: queue.length,
    totalBytes: totalBytes(queue),
    finishedFiles: 0,
    finishedBytes: 0,
    inFlight: new Map(),
    saved: 0,
    skipped: skip.size,
    failed: [],
    lastError: "",
    samples: [],
    frame: 0,
    wakeLock: null,
  };
  activeRun = run;
  // Don't cover the Next album screen if the person is naming one right now.
  if (!nextSelection) renderSending();
  await keepScreenOn(run);

  const worker = async () => {
    while (queue.length > 0 && !run.cancelled && !run.fatal) {
      const item = queue.shift() as Picked;
      await sendOne(run, item);
    }
  };
  await Promise.all(Array.from({ length: PARALLEL_UPLOADS }, worker));

  void run.wakeLock?.release().catch(() => undefined);
  if (run.cancelled) return;
  activeRun = null;

  if (run.fatal) {
    if (run.fatal.status === 401) {
      forgetKey();
      return renderConnect("The laptop's code has changed. Enter the new code to reconnect.");
    }
    run.lastError = run.fatal.message;
    // Everything not sent yet counts as failed so it can be retried.
    run.failed.push(...queue);
  }

  try {
    await finishBatch(run.batchId);
  } catch {
    // The summary below comes from this phone's own counts either way.
  }
  session.done.push(run);
  const next = session.queue.shift();
  if (next) return sendItems(next.items, next.album);
  // Naming the next album: it starts from that screen instead.
  if (!nextSelection) renderDone();
}

async function sendOne(run: Run, item: Picked): Promise<void> {
  for (let attempt = 0; attempt <= RETRY_DELAYS_MS.length; attempt++) {
    if (attempt > 0) {
      await sleep(RETRY_DELAYS_MS[attempt - 1]);
      if (run.cancelled || run.fatal) return;
    }
    run.inFlight.set(item.id, { name: item.name, sent: 0, size: item.file.size });
    schedulePaint();
    const upload = uploadFile(run.batchId, item.id, item.file, (sent) => {
      const entry = run.inFlight.get(item.id);
      if (entry) entry.sent = Math.min(sent, item.file.size);
      schedulePaint();
    });
    run.uploads.set(item.id, upload);
    try {
      const result = await upload.done;
      run.finishedFiles += 1;
      run.finishedBytes += item.file.size;
      if (result.status === "saved") run.saved += 1;
      else run.skipped += 1;
      return;
    } catch (error) {
      const err = asApiError(error);
      if (run.cancelled) return;
      if (err.status === 401 || err.code === "batch_not_found" || err.code === "cancelled") {
        run.fatal = err;
        run.failed.push(item);
        return;
      }
      if (!err.retryable || attempt === RETRY_DELAYS_MS.length) {
        run.failed.push(item);
        run.lastError = err.message;
        run.finishedFiles += 1;
        run.finishedBytes += item.file.size;
        return;
      }
    } finally {
      run.uploads.delete(item.id);
      run.inFlight.delete(item.id);
      schedulePaint();
    }
  }
}

async function keepScreenOn(run: Run): Promise<void> {
  const wakeLock = (navigator as Navigator & { wakeLock?: { request: (type: "screen") => Promise<Run["wakeLock"]> } })
    .wakeLock;
  if (!wakeLock) return;
  try {
    run.wakeLock = await wakeLock.request("screen");
  } catch {
    // Not allowed (for example outside a secure context): the hint on screen covers it.
  }
}

async function cancelRun(): Promise<void> {
  const run = activeRun;
  if (!run) return;
  run.cancelled = true;
  activeRun = null;
  const waiting = session.queue.length;
  session.queue = [];
  run.uploads.forEach((upload) => upload.abort());
  void run.wakeLock?.release().catch(() => undefined);
  try {
    await cancelBatch(run.batchId);
  } catch {
    // The laptop drops unfinished parts on its own when the connection closes.
  }
  const saved = session.done.reduce((sum, done) => sum + done.saved, run.saved);
  renderHome(
    `Sending cancelled${waiting ? `, along with ${plural(waiting, "album", "albums")} that ${waiting === 1 ? "was" : "were"} waiting` : ""}. ` +
      `${plural(saved, "file", "files")} that finished ${saved === 1 ? "is" : "are"} on the laptop.`,
  );
}

function renderDone(): void {
  const runs = session.done;
  if (runs.length === 0) return renderHome();
  const saved = runs.reduce((sum, run) => sum + run.saved, 0);
  const skipped = runs.reduce((sum, run) => sum + run.skipped, 0);
  const failed = runs.reduce((sum, run) => sum + run.failed.length, 0);
  const lastError = runs.map((run) => run.lastError).filter(Boolean).pop() ?? "";
  const folders = Array.from(new Set(runs.map((run) => run.folder)));
  const ok = failed === 0;
  const title = ok ? "All sent" : saved + skipped === 0 ? "Nothing was sent" : "Sent, with some problems";
  const where =
    folders.length === 1
      ? `Saved in “${escape(folders[0])}” on ${escape(laptopName)}.`
      : `Saved in ${folders.length} albums on ${escape(laptopName)}: ${folders.map((f) => `“${escape(f)}”`).join(", ")}.`;
  show(
    `<div class="status-icon ${ok ? "ok" : "warn"}">${icon(ok ? "check" : "alert", 28)}</div>
     <h1>${title}</h1>
     <p class="lead">${where}</p>
     <dl class="stats">
       <div><dt>Sent</dt><dd>${saved.toLocaleString()}</dd></div>
       <div><dt>Already there</dt><dd>${skipped.toLocaleString()}</dd></div>
       <div class="${failed ? "has-failed" : ""}"><dt>Failed</dt><dd>${failed.toLocaleString()}</dd></div>
     </dl>
     ${failed && lastError ? `<p class="error" role="alert">${escape(lastError)}</p>` : ""}`,
    failed
      ? `<button class="btn primary" id="retry-failed" type="button">${icon("retry", 18)} Retry ${plural(failed, "file", "files")}</button>
         <button class="btn ghost" id="more" type="button">Send something else</button>`
      : `<button class="btn primary" id="more" type="button">Send more</button>`,
  );
  $("#more").addEventListener("click", () => renderHome());
  app.querySelector("#retry-failed")?.addEventListener("click", () => {
    // Each album's failed files go back to their own album, one after another.
    const retry = runs.filter((run) => run.failed.length > 0);
    session = { done: [], queue: retry.slice(1).map((run) => ({ items: run.failed, album: run.album })) };
    const first = retry[0];
    selection = { items: first.failed, album: first.album, ignored: 0 };
    void sendItems(first.failed, first.album);
  });
}

// ------------------------------------------------------------------ start

async function boot(): Promise<void> {
  const urlKey = new URLSearchParams(location.search).get("k");
  if (urlKey) localStorage.setItem(KEY_STORE, urlKey);
  accessKey = urlKey ?? localStorage.getItem(KEY_STORE) ?? "";
  device = localStorage.getItem(DEVICE_STORE) || defaultDevice();
  setCredentials(accessKey, device);

  if (!accessKey) return renderConnect();
  renderLoading();
  try {
    const info = await hello();
    laptopName = info.laptopName;
    saveKey(accessKey);
    renderHome();
  } catch (error) {
    const err = asApiError(error);
    if (err.status === 401) {
      forgetKey();
      renderConnect("The laptop's code has changed. Enter the new code to reconnect.");
    } else {
      renderUnreachable(err);
    }
  }
}

pickBrowse.addEventListener("change", () => onPicked(pickBrowse));
// Fired when the picker is closed without choosing (Chrome 113+, Safari 16.4+).
pickBrowse.addEventListener("cancel", () => {
  pickingMore = false;
});
window.addEventListener("beforeunload", (event) => {
  if (activeRun) event.preventDefault();
});

void boot();
