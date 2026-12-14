import init, { CanvasDemo } from "./revive.js";

const canvas = document.querySelector("canvas");
const now = () => Math.round(performance.now() * 1000);
const modified = event => event.metaKey || event.ctrlKey || event.altKey || event.shiftKey;

async function start() {
  const { memory } = await init();
  const context = canvas.getContext("2d", { alpha: false });
  if (!context) throw new Error("Canvas 2D is unavailable.");

  let demo;
  let scale;
  let scheduled = false;
  let requests = 0;
  let frames = 0;
  function schedule() {
    if (scheduled || !demo.requested()) return;
    scheduled = true;
    requests += 1;
    requestAnimationFrame(draw);
  }

  function draw() {
    scheduled = false;
    const { width, height } = canvas;
    const offset = demo.render(now());
    const pixels = new Uint8ClampedArray(memory.buffer, offset, 4 * width * height);
    context.putImageData(new ImageData(pixels, width, height), 0, 0);
    schedule();
    // A read-only observation point for the extracted-package test.
    canvas.dataset.frame = JSON.stringify({
      frames: ++frames, requests, scheduled, scale, zoom: demo.zoom(),
      opacity: demo.opacity(), selected: demo.selected(), builds: demo.builds(),
    });
  }

  function fit() {
    const box = canvas.getBoundingClientRect();
    const dpr = devicePixelRatio;
    const w = Math.max(1, Math.round(box.width * dpr));
    const h = Math.max(1, Math.round(box.height * dpr));
    if (canvas.width === w && canvas.height === h && scale === dpr) return;
    if (demo) demo.resize(w, h, dpr);
    else demo = new CanvasDemo(w, h, dpr);
    scale = dpr;
    canvas.width = w;
    canvas.height = h;
    schedule();
  }
  function watchDensity() {
    fit();
    matchMedia(`(resolution: ${devicePixelRatio}dppx)`)
      .addEventListener("change", watchDensity, { once: true });
  }
  watchDensity();
  new ResizeObserver(fit).observe(canvas);
  window.addEventListener("resize", fit);

  function point(event) {
    const box = canvas.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  }
  function reply(event, handled) {
    if (handled) event.preventDefault();
    schedule();
  }

  let pointer = null;
  function cancel() {
    pointer = null;
    demo.cancel();
  }
  canvas.addEventListener("pointerdown", event => {
    if (!event.isPrimary || event.button !== 0 || pointer !== null) return;
    canvas.focus({ preventScroll: true });
    pointer = event.pointerId;
    canvas.setPointerCapture(pointer);
    demo.press(...point(event));
  });
  canvas.addEventListener("pointerup", event => {
    if (event.pointerId !== pointer) return;
    if (event.button !== 0) return cancel();
    pointer = null;
    reply(event, demo.release(...point(event), now()));
  });
  for (const name of ["pointercancel", "lostpointercapture"]) {
    canvas.addEventListener(name, event => {
      if (event.pointerId === pointer) cancel();
    });
  }
  canvas.addEventListener("blur", cancel);
  window.addEventListener("blur", cancel);
  canvas.addEventListener("keydown", event => {
    if (event.key.toLowerCase() !== "z" || event.isComposing) return;
    reply(event, demo.key_z(modified(event), event.repeat, now()));
  });
  canvas.addEventListener("wheel", event => {
    if (modified(event) || !event.deltaY) return;
    const unit = event.deltaMode === WheelEvent.DOM_DELTA_PIXEL ? 0.01
      : event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 1 : canvas.clientHeight / 100;
    reply(event, demo.wheel(-event.deltaY * unit, ...point(event), now()));
  }, { passive: false });
  canvas.focus({ preventScroll: true });
}

start().catch(error => {
  const alert = document.querySelector("[role=alert]");
  alert.textContent = `Revive Graphics could not start. ${error.message ?? error}`;
  alert.hidden = false;
  throw error;
});
