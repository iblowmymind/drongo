// What a program asks of the browser and Rust can't say shortly: see
// src/host/web.  Nothing here knows which program it is.

export function sleep(ms) {
  return new Promise((done) => setTimeout(done, ms));
}

// One request to the server this page is from: its status and its body.
export async function post(path, server, idle, body, ms) {
  const headers = { "Content-Type": "application/json", "X-Drongo-Idle": String(idle) };
  if (server) headers["X-Drongo-Server"] = server;
  const answer = await fetch(path, { method: "POST", headers, body, cache: "no-store", credentials: "same-origin", redirect: "error", signal: AbortSignal.timeout(ms) });
  return [answer.status, new Uint8Array(await answer.arrayBuffer())];
}

// A part of a picked file, read while the caller waits.  A request for a
// blob is the only read a page can wait for; it answers text, which begins
// with a byte of ours, or the file's first bytes could pass for the mark
// that changes how text is read.
export function readNow(file, start, end) {
  const url = URL.createObjectURL(new Blob(["x", file.slice(start, end)]));
  try {
    const r = new XMLHttpRequest();
    r.open("GET", url, false);
    r.overrideMimeType("text/plain; charset=x-user-defined");
    r.send();
    const text = r.responseText;
    const bytes = new Uint8Array(Math.max(text.length - 1, 0));
    for (let i = 0; i < bytes.length; i++) bytes[i] = text.charCodeAt(i + 1) & 0xff;
    if (bytes.length !== Math.min(end, file.size) - Math.min(start, file.size)) throw new Error("the file has changed or gone");
    return bytes;
  } finally {
    URL.revokeObjectURL(url);
  }
}

// The browser's file picker: [path, File] for each file picked, a folder's
// with the folder's name first.  Nothing when it is closed.
export function pick(many, folder) {
  return new Promise((done) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = many;
    input.webkitdirectory = folder;
    input.addEventListener("change", () => done(Array.from(input.files, (f) => [f.webkitRelativePath || f.name, f])));
    input.addEventListener("cancel", () => done([]));
    input.click();
  });
}

// Tell `dropped` of what is let go of over the page, as `pick` does, and
// what could not be read, with why, and `over` of where files are dragged.
// A folder dropped is read whole; an empty one is [path, null].
export function watchDrops(over, dropped) {
  const walk = async (entry, before, out) => {
    const path = before + entry.name;
    if (entry.isFile) {
      out.push([path, await new Promise((ok, no) => entry.file(ok, no))]);
      return;
    }
    out.push([path, null]);
    const reader = entry.createReader();
    for (;;) {
      const some = await new Promise((ok, no) => reader.readEntries(ok, no));
      if (some.length === 0) return;
      for (const e of some) await walk(e, path + "/", out);
    }
  };
  addEventListener("dragover", (e) => over(e.clientX, e.clientY), true);
  addEventListener("drop", async (e) => {
    e.preventDefault();
    // Both are empty once this event is over.
    const entries = Array.from(e.dataTransfer.items, (i) => i.webkitGetAsEntry?.()).filter(Boolean);
    const files = Array.from(e.dataTransfer.files, (f) => [f.name, f]);
    const out = [];
    const unread = [];
    for (const entry of entries) {
      try {
        await walk(entry, "", out);
      } catch (why) {
        unread.push([entry.name, why.message]);
      }
    }
    dropped(entries.length ? out : files, unread);
  }, true);
}

export function say(text) {
  document.body.textContent = text;
}

function link(url, name) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
}

// Have the browser save a file.
export function download(name, bytes) {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  link(url, name);
  setTimeout(() => URL.revokeObjectURL(url), 60000);
}

// Show the browser's print dialog for a PDF.
export function printPdf(bytes) {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
  const frame = document.createElement("iframe");
  frame.style.cssText = "position:fixed;width:1px;height:1px;right:0;bottom:0;border:0;opacity:0";
  frame.addEventListener("load", () => {
    try {
      frame.contentWindow.focus();
      frame.contentWindow.print();
    } catch {
      open(url, "_blank");
    }
  });
  frame.src = url;
  document.body.append(frame);
  setTimeout(() => {
    frame.remove();
    URL.revokeObjectURL(url);
  }, 600000);
}

// Copying where the page may not write the clipboard itself, over plain
// HTTP from another computer: the browser's own Copy, given our text.
let copying = null;
export function watchCopies() {
  for (const kind of ["copy", "cut"]) {
    addEventListener(kind, (e) => {
      if (copying === null) return;
      e.clipboardData.setData("text/plain", copying);
      e.preventDefault();
      e.stopImmediatePropagation();
    }, true);
  }
}
export function copy(text) {
  copying = text;
  document.execCommand("copy");
  copying = null;
}

// eframe takes typing from a hidden input, and forgets what is in it only
// when it takes the focus away itself: after a click did, the next password
// field was given what the last field was, too.  A key without a letter has
// it forget.
export function watchTyping() {
  addEventListener("focusout", (e) => {
    if (e.target instanceof HTMLInputElement) e.target.dispatchEvent(new KeyboardEvent("keydown", { key: "Unidentified", keyCode: 1 }));
  }, true);
}

// The browser's own Find sees none of the page's text; the reader's does.
export function keepFind() {
  addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && !e.altKey && e.key.toLowerCase() === "f") e.preventDefault();
  }, true);
}

export function pasteText() {
  return navigator.clipboard?.readText ? navigator.clipboard.readText() : Promise.reject(new Error("not over plain HTTP"));
}

// Which page of the program is shown, kept in the address after a #, so
// that loading it again comes back there.
export function shown() {
  return location.hash.slice(1);
}

export function show(name) {
  if (name !== shown()) {
    history.replaceState(null, "", name ? "#" + name : location.pathname);
  }
}

// One letter in the system's monospaced font, white on nothing.  Browsers
// that hide what the computer draws from pages give other pixels than were
// drawn: then none, and the page uses a font of its own.
let pen;
export function drawLetter(text, size) {
  if (pen === undefined) {
    pen = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
    if (pen) {
      pen.fillStyle = "#fff";
      pen.fillRect(0, 0, 8, 8);
      const seen = pen.getImageData(0, 0, 16, 8).data;
      if (!seen.every((v, i) => v === (i % 64 < 32 ? 255 : 0))) pen = null;
    }
  }
  if (!pen) return undefined;
  const font = `${size}px ui-monospace, Menlo, Consolas, monospace`;
  pen.font = font;
  const m = pen.measureText(text);
  const left = Math.ceil(m.actualBoundingBoxLeft) + 1;
  const above = Math.ceil(m.actualBoundingBoxAscent) + 1;
  const width = left + Math.ceil(m.actualBoundingBoxRight) + 1;
  const height = above + Math.ceil(m.actualBoundingBoxDescent) + 1;
  if (!(width > 0 && height > 0 && width < 1024 && height < 1024)) return undefined;
  // A new size empties the canvas and forgets the font.
  pen.canvas.width = width;
  pen.canvas.height = height;
  pen.font = font;
  pen.fillStyle = "#fff";
  pen.fillText(text, left, above);
  return { width, height, left, above, advance: m.width, pixels: new Uint8Array(pen.getImageData(0, 0, width, height).data.buffer) };
}
