import test from "node:test";
import assert from "node:assert/strict";
import { parseStatus, period, ageText, nextReset, tokenCount } from "../src/aiStatus.ts";

const now = 1798488000;
const quota = {usedPercent: 0, windowMinutes: 300, resetsAt: now + 600};
const sample = { state: "ready", consented: true, observedAt: now - 85, sessionTokens: 123000, limits: [quota] };

test("revocation is available when plugins are disabled and cannot expose counters", () => {
  const muted = { ...sample, state: "disabled", reason: "plugins" };
  assert.equal(parseStatus(muted).consented, true);
  assert.equal(parseStatus(muted).sessionTokens, null);
  assert.equal(parseStatus({ ...muted, consented: false }).consented, false);
  assert.throws(() => parseStatus({ ...sample, consented: "yes" }));
  assert.throws(() => parseStatus({ ...sample, consented: false }));
});

test("usage preserves real zero, unknown counters and stale status separately", () => {
  assert.deepEqual(parseStatus(sample).limits[0], quota);
  assert.equal(parseStatus({ ...sample, state: "stale", sessionTokens: null }).sessionTokens, null);
  assert.equal(parseStatus({ ...sample, state: "disabled", reason: "codex" }).limits.length, 0);
  assert.equal(parseStatus({ ...sample, state: "unavailable" }).sessionTokens, null);
  for (const invalid of [-1, 150, NaN, "70", 3.2]) {
    assert.throws(() => parseStatus({ ...sample, limits: [{...quota, usedPercent:invalid}] }));
  }
  for (const invalid of [null, {}, false, { ...sample, limits: {} }, { ...sample, observedAt: 1e15 },
    { ...sample, sessionTokens: -1 }, { ...sample, limits: [quota, quota, quota] }]) {
    assert.throws(() => parseStatus(invalid));
  }
});
test("quota labels reflect real window sizes, reset times and known freshness", () => {
  assert.equal(period(300,true),"5 ч");
  assert.equal(period(10080,false),"7 days");
  assert.equal(period(1440,false),"1 day");
  assert.equal(period(90,true),"90 мин");
  assert.equal(period(0,true),"Лимит");
  assert.equal(nextReset(null, now, true),"Сброс неизвестен");
  assert.equal(nextReset(now-1, now, false),"Awaiting update");
  assert.equal(nextReset(now+600,now,true),"Сброс через 10 мин");
  assert.match(nextReset(now+5100,now,false),/1h 25m/);
  assert.ok(nextReset(now+200000,now,true).length > 8);
  assert.equal(ageText(now,now,true),"Только что");
  assert.equal(ageText(now-120,now,false),"2 min ago");
  assert.equal(ageText(null,now,true),"Нет отметки времени");
  assert.equal(ageText(now-4200,now,true),"1 ч назад");
  assert.equal(tokenCount(null,false),"—");
  assert.equal(tokenCount(0,true),"0");
  assert.match(tokenCount(123000,false),/123/);
});
