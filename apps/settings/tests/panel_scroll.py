"""After building Settings, run python tests/panel_scroll.py with Playwright Chromium.

The production React bundle is real. Only Tauri and incoming notices are
simulated. The host window and Windows compositor require separate native QA.
"""
from contextlib import contextmanager

from playwright.sync_api import expect, sync_playwright

from settings_matrix import DIST, fixture
from urllib.parse import urlsplit


HOST = """
window.commands = [];
window.tools = [];
const notices = new Promise(resolve => {
  window.deliver = () => resolve(Array.from({length:10}, (_,i) => ({
    id:i+1, at:Date.now()-i*60000, app:'Тестовое приложение ' + i,
    title:'Уведомление ' + i + '. Документы успешно скопированы в выбранную папку.',
    body:'Подробности синхронизации доступны в журнале приложения. Проверьте копию.'
  })));
});
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {unregisterListener() {}};
window.__TAURI_INTERNALS__ = {
  metadata:{currentWindow:{label:'center'}}, transformCallback:() => 1,
  async invoke(cmd, args) {
    window.commands.push(cmd);
    switch (cmd) {
      case 'plugin:event|listen': return 1;
      case 'get_config': return {language:'ru'};
      case 'center_page': return 'control';
      case 'winrust_status': return {explorer:true,search:true,manager:true};
      case 'memory_tool': window.tools.push(args.tool); return;
      case 'center_audio': return {percent:0, muted:false};
      case 'center_notices': return notices;
      case 'center_snapshot': return {
        cpu:3, ram:34, battery:75, network:'Wi-Fi',
        up:'0 KB/s', down:'1 KB/s', plugins:['UTC 10:00']
      };
      default: return null;
    }
  }
};
"""


def layout(page):
    # Sample after the layout and any queued frame callbacks have run.
    page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
    faults = page.evaluate("""() => {
      const faults = [];
      const body = document.querySelector('.cc-body');
      const viewport = body.getBoundingClientRect();
      if (body.scrollWidth > body.clientWidth + 1) faults.push('horizontal overflow');
      for (const selector of ['html','body','#root','.cc-panel','.cc-body']) {
        const style = getComputedStyle(document.querySelector(selector));
        if (style.backgroundColor !== 'rgba(0, 0, 0, 0)' || style.backgroundImage !== 'none')
          faults.push('unexpected background on ' + selector);
      }
      for (const el of document.querySelectorAll('.cc-panel button,.cc-panel input')) {
        const r = el.getBoundingClientRect();
        if (!r.width || !r.height) continue;
        if (r.left < -1 || r.right > innerWidth + 1) faults.push('outside width');
        if (body.contains(el)) {
          if (r.top + body.scrollTop < viewport.top-1 ||
              r.bottom + body.scrollTop > viewport.top + body.scrollHeight+1)
            faults.push('unreachable control');
        } else if (r.top < viewport.bottom-1 || r.bottom > innerHeight+1 ||
                   !el.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2))) {
          faults.push('covered or displaced toolbar');
        }
      }
      return faults;
    }""")
    assert not faults, faults


def scroll(page, position):
    body = page.locator(".cc-body")
    body.evaluate("(el, y) => el.scrollTop = y === 'end' ? el.scrollHeight : y", position)
    if position == "end":
        assert body.evaluate("e => e.scrollTop>0 && Math.abs(e.scrollHeight-e.clientHeight-e.scrollTop)<1.1")
    else:
        assert abs(body.evaluate("e => e.scrollTop") - position) < 1
    layout(page)


@contextmanager
def panel_page(browser, height, scale, theme):
    with browser.new_context(viewport={"width": 420, "height": height}, device_scale_factor=scale,
                             color_scheme=theme, locale="ru-RU") as context:
        context.route("**/*", fixture)
        page = context.new_page()
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.add_init_script(HOST)
        page.set_default_timeout(6000)
        page.goto("https://fixture.invalid/")
        expect(page.locator(".cc-audio input")).to_be_visible()
        # The short-lived control panel and notch should never parse the
        # complete settings UI, wallpaper catalogue and eleven translations.
        assets = page.evaluate("""() => performance.getEntriesByType('resource')
            .map(r => r.name).filter(url => url.endsWith('.js'))""")
        size = sum((DIST / urlsplit(url).path.lstrip("/")).stat().st_size for url in set(assets))
        assert 0 < size < 480_000, f"Unexpected panel JavaScript payload: {size} bytes"
        assert page.evaluate("devicePixelRatio") == scale
        yield page
        assert not errors, errors
        count = page.evaluate("commands.filter(c => c === 'center_surfaces').length")
        assert count == 0, f"{scale=} sent {count} native masks during reflow or scroll"


def check(browser, scale, theme):
    with panel_page(browser, 630, scale, theme) as page:
        layout(page)
        assert not page.evaluate("commands.includes('memory_snapshot') || commands.includes('memory_tool')")
        for action in ["explorer", "search", "winrust"]:
            button = page.locator(f'[data-winrust="{action}"]')
            expect(button).to_be_enabled()
            button.click()
        assert page.evaluate("tools") == ["explorer", "search", "winrust"]
        assert not page.evaluate("commands.includes('plugin:window|close')")
        page.locator('[data-panel="notifications"]').click()
        expect(page.locator(".nc-empty")).to_be_visible()
        layout(page)
        page.evaluate("window.deliver()")
        cards = page.locator(".nc-notice")
        expect(cards).to_have_count(2)
        layout(page)
        # A 56 CSS pixel shift at 125% reproduces a 70 physical pixel scroll.
        if page.locator(".cc-body").evaluate("e => e.scrollHeight-e.clientHeight >= 56"):
            scroll(page, 56)
            scroll(page, 0)
        more = page.locator(".nc-batch button[aria-expanded]")
        more.click()
        expect(cards).to_have_count(10)
        scroll(page, 56)
        scroll(page, "end")
        for selector in (".nc-calendar", ".nc-clock", ".nc-system", ".nc-footer"):
            expect(page.locator(selector)).to_be_in_viewport(ratio=0.99)
        page.locator(".nc-clock").click()
        expect(page.locator(".nc-clock")).to_have_attribute("aria-pressed", "true")
        page.locator(".nc-footer button[aria-expanded]").click()
        expect(page.locator(".nc-editor")).to_be_in_viewport(ratio=0.99)
        layout(page)
        scroll(page, 0)
        more.click()
        expect(cards).to_have_count(2)
        layout(page)
        page.locator('[data-panel="control"]').click()
        expect(page.locator(".cc-audio input")).to_be_visible()
        layout(page)
        gap = page.evaluate("""() => {
          const a = document.querySelector('[data-action=network]').getBoundingClientRect();
          const b = document.querySelector('.cc-player').getBoundingClientRect();
          return [(a.right + b.left)/2, a.top + a.height/2];
        }""")
        assert not page.evaluate("commands.includes('plugin:window|close')")
        page.mouse.click(*gap)
        page.wait_for_function("commands.includes('plugin:window|close')")
    print(f"PASS {scale:.0%} {theme}")


def height_check(browser, height):
    with panel_page(browser, height, 1.25, "dark") as page:
        for index, panel in enumerate(("control", "notifications", "control")):
            if index:
                page.locator(f'[data-panel="{panel}"]').click()
            if panel == "notifications":
                page.evaluate("window.deliver()")
                expect(page.locator(".nc-notice").first).to_be_visible()
            else:
                expect(page.locator(".cc-audio input")).to_be_visible()
            layout(page)
            top, bottom, gap = page.evaluate("""() => {
              const rect = selector => document.querySelector(selector).getBoundingClientRect();
              const bar = rect('.cc-panel > nav');
              return [rect('[data-action=network],.nc-notice').top, innerHeight-bar.bottom,
                      bar.top-rect('.cc-readings,.nc-footer').bottom];
            }""")
            assert -1 <= top <= 20, (panel, height, "top inset", top)
            assert -1 <= bottom <= 10, (panel, height, "bottom inset", bottom)
            assert page.locator(".cc-panel").evaluate("el => el.offsetWidth") == (
                358 if panel == "control" else 384
            )
            if height >= 900:
                if panel == "notifications":
                    assert 0 <= gap <= 40, (panel, height, "toolbar gap", gap)
                    assert page.locator(".nc-notice").count() > 2
                    assert page.evaluate("""() => {
                      const rect = s => document.querySelector(s).getBoundingClientRect();
                      return rect('.nc-widgets').top - rect('.nc-events').bottom <= 20;
                    }""")
                else:
                    compact = page.evaluate("""() => {
                      const rect = s => document.querySelector(s).getBoundingClientRect();
                      const player = rect('.cc-player');
                      return rect('[data-action=network]').right < player.left &&
                        rect('[data-action=bluetooth]').bottom <= player.bottom + 1 &&
                        [...document.querySelectorAll('.cc-tiles [data-action]')].every(b => b.offsetHeight <= 90);
                    }""")
                    assert compact, (panel, height, "stretched tiles")
                    expect(page.locator('[data-winrust="winrust"]')).to_be_in_viewport(ratio=0.99)
                    if height > 1200:
                        expect(page.locator(".cc-history").last).to_be_in_viewport(ratio=0.99)
                        assert 0 <= gap <= 40, (panel, height, "bottom status gap", gap)
            elif panel == "notifications":
                page.locator(".nc-batch button[aria-expanded]").click()
                expect(page.locator(".nc-notice")).to_have_count(10)
                scroll(page, "end")
                expect(page.locator(".nc-footer")).to_be_in_viewport(ratio=0.99)
                scroll(page, 0)
    print(f"PASS 420x{height} at 125%")


if __name__ == "__main__":
    with sync_playwright() as pw:
        chromium = pw.chromium.launch(headless=True)
        for factor, scheme in [(1.25, "dark"), (1, "light"), (1.5, "dark")]:
            check(chromium, factor, scheme)
        for height in (1420, 1340, 900, 480):
            height_check(chromium, height)
        chromium.close()
