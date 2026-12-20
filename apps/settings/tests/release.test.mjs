import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import test from "node:test";
import { renderToStaticMarkup } from "react-dom/server";
import { transformWithEsbuild } from "vite";

const source = readFileSync(new URL("../src/UpdateBanner.tsx", import.meta.url), "utf8");
const { code } = await transformWithEsbuild(source, "UpdateBanner.tsx", {
  format: "cjs", jsx: "automatic",
});
const mod = { exports: {} };
new Function("require", "module", "exports", code)(createRequire(import.meta.url), mod, mod.exports);
const t = JSON.parse(readFileSync(new URL("../src/i18n/en.json", import.meta.url), "utf8"));
const info = { version: "0.3.0" };

test("Dock never launches the legacy updater and Settings has no installation command", () => {
  const dock = readFileSync(new URL("../../dock/src/app/lifecycle.rs", import.meta.url), "utf8");
  const settings = readFileSync(new URL("../src-tauri/src/main.rs", import.meta.url), "utf8");
  assert.equal(dock.includes("--update"), false);
  assert.equal(/\b(tauri_plugin_updater|install_update|download_and_install)\b/.test(settings), false);
});

test("the release banner exposes only dismiss and open actions", () => {
  const calls = [];
  const view = mod.exports.UpdateBanner({
    info, t, opening: false, failed: false,
    onOpen: (...args) => calls.push(["open", ...args]), onLater: () => calls.push(["later"]),
  });
  assert.match(renderToStaticMarkup(view), /0\.3\.0/);
  const actions = view.props.children.at(-1).props.children.filter(Boolean);
  assert.equal(actions.length, 2);
  for (const action of actions) action.props.onClick();
  assert.deepEqual(calls, [["later"], ["open"]]);
});

test("opening disables repeated clicks and failures still allow dismissal", () => {
  const render = (opening, failed) => renderToStaticMarkup(mod.exports.UpdateBanner({ info, t, opening, failed }));
  assert.match(render(true, false), /disabled/);
  assert.doesNotMatch(render(true, false), /progressbar/);
  assert.match(render(false, true), /update-detail-error/);
  assert.equal(render(false, true).match(/<button/g)?.length, 2);
});
