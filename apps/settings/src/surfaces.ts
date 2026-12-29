import { invoke } from "@tauri-apps/api/core";

// Share the actual client geometry with the acrylic host. Observe geometry,
// not text/attribute changes from clocks or level meters on every tick.
export function watchSurfaces(detached: boolean) {
  const panel = document.querySelector<HTMLElement>(".cc-panel");
  const clear = () => void invoke("center_surfaces", { rects: [] }).catch(() => undefined);
  if (!detached || !panel) {
    clear();
    return;
  }
  const body = panel.querySelector<HTMLElement>(".cc-body");
  if (!body) return;
  let frame = 0, last = "", disposed = false;
  function paint() {
    frame = 0;
    if (disposed || !panel || !body || !panel.isConnected) return;
    const rects: number[][] = [], clip = body.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const px = (value: number) => Math.round(value * dpr);
    for (const tile of panel.querySelectorAll<HTMLElement>("[data-glass]")) {
      const r = tile.getBoundingClientRect();
      const top = body.contains(tile) ? Math.max(r.top, clip.top) : r.top;
      const bottom = body.contains(tile) ? Math.min(r.bottom, clip.bottom) : r.bottom;
      if (bottom - top < 1 || r.width < 1) continue;
      const radius = Math.min(parseFloat(getComputedStyle(tile).borderTopLeftRadius) || 0,
        r.width / 2, (bottom - top) / 2);
      rects.push([px(r.left), px(top), px(r.right)-px(r.left), px(bottom)-px(top), px(radius)]);
    }
    const key = JSON.stringify(rects);
    if (last === key) return;
    last = key;
    void invoke("center_surfaces", { rects }).catch(() => { if (!disposed) clear(); });
  }
  const schedule = () => { if (!disposed && !frame) frame = requestAnimationFrame(paint); };
  const observer = new ResizeObserver(schedule);
  const observe = () => {
    observer.disconnect();
    observer.observe(body);
    panel.querySelectorAll("[data-glass]").forEach(node => observer.observe(node));
    schedule();
  };
  const children = new MutationObserver(records => {
    if (records.some(r => [...r.addedNodes, ...r.removedNodes].some(n => n.nodeType === 1))) observe();
  });
  children.observe(body, { childList: true, subtree: true });
  body.addEventListener("scroll", schedule);
  window.addEventListener("resize", schedule);
  observe();
  return () => {
    disposed = true;
    cancelAnimationFrame(frame);
    body.removeEventListener("scroll", schedule);
    window.removeEventListener("resize", schedule);
    observer.disconnect();
    children.disconnect();
  };
}
