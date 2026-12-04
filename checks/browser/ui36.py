import asyncio, json
from playwright.async_api import async_playwright
# Small things that must not slip: the page buttons in the menu bar stay where they are when a solve starts and as its
# clock grows; the side tabs stay on one row side by side; number fields show their whole number; the chart tooltip
# stays inside its panel; a node lock shows a paired-bar chart of average results and reports in the menu bar; and the
# engine sound's weight sits low. About three minutes.
PATCH = """() => { window.__ctxs = []; window.AudioContext = class extends OfflineAudioContext { constructor() { super(1, 44100 * 4, 44100); window.__ctxs.push(this); } close() { return Promise.resolve(); } }; }"""
BANDS = """async () => { const c = window.__ctxs.pop(); if (!c) return null; const b = await c.startRendering(); const d = b.getChannelData(0); const sr = 44100;
  // energy in three bands by filtering in the time domain: one-pole low-passes at 300 Hz and 1 kHz
  const lp = (x, hz) => { const a = 1 - Math.exp(-2 * Math.PI * hz / sr); const y = new Float32Array(x.length); let s = 0; for (let i = 0; i < x.length; i++) { s += a * (x[i] - s); y[i] = s; } return y; };
  const e = x => { let s = 0; for (let i = 0; i < x.length; i++) s += x[i] * x[i]; return s; };
  const l3 = lp(lp(d, 300), 300), l10 = lp(lp(d, 1000), 1000); const all = e(d), low = e(l3), mid = Math.max(0, e(l10) - low);
  let last = 0; for (let i = d.length - 1; i > 0; i--) if (Math.abs(d[i]) > 0.01) { last = i; break; }
  let peak = 0; for (let i = 0; i < d.length; i++) peak = Math.max(peak, Math.abs(d[i]));
  return { under300Hz: Math.round(100 * low / all) + '%', from300to1000Hz: Math.round(100 * mid / all) + '%', over1000Hz: Math.round(100 * Math.max(0, all - low - mid) / all) + '%', seconds: Math.round(last / sr * 10) / 10, peak: Math.round(peak * 100) / 100 }; }"""
NAV = """() => [...document.querySelectorAll('nav .order-2 > button')].map(e => Math.round(e.getBoundingClientRect().left))"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        for W in (1920, 1280, 1080):
            pg = await (await b.new_context(viewport={"width": W, "height": 900})).new_page(); errs = []
            pg.on("pageerror", lambda e: errs.append(str(e)))
            await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
            async def setup(kind, cards):
                await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
                await pg.get_by_role("button", name="Tournament").click(); await pg.wait_for_timeout(300)
                await pg.get_by_role("button", name=kind).click(); await pg.wait_for_timeout(800)
                await pg.get_by_role("button", name="Clear", exact=True).click()
                for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
                await pg.wait_for_timeout(2500)
            # 1. the menu bar: where the page buttons sit before a solve, as it starts, and with a long clock
            await setup("Raise and one call", ["K♠", "7♥", "2♦"])
            rest = await pg.evaluate(NAV)
            await pg.get_by_role("button", name="Solve this spot").click(); await pg.wait_for_timeout(1500)
            start = await pg.evaluate(NAV); pill = pg.locator(".solve-pill"); w1 = (await pill.bounding_box())["width"]
            await pg.evaluate("document.querySelector('.solve-pill .tabular-nums').textContent = '100% · 59m 59s'"); await pg.wait_for_timeout(100)
            long = await pg.evaluate(NAV); w2 = (await pill.bounding_box())["width"]
            over = await pg.evaluate("(() => { const n = document.querySelector('nav'); return n.scrollWidth > n.clientWidth + 1; })()")
            ok = rest[1:] == start[1:] == long[1:] and w1 == w2 and not over  # (a Result button may join the row later; the others must not move)
            print(f"{W}: page buttons at rest {rest} | solving {start} | long clock {long} | pill {w1:.0f}px then {w2:.0f}px | bar overflows: {over} -> {'steady' if rest == start == long and w1 == w2 and not over else 'MOVES'}")
            if not (rest == start == long and w1 == w2 and not over): bad.append(f"menu bar at {W}")
            if W == 1920: await pg.screenshot(path="/tmp/shots/nav-pill.png", clip={"x": 0, "y": 0, "width": 1920, "height": 60})
            await pg.get_by_role("button", name="Stop early").click()
            await pg.wait_for_function("[...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=120000); await pg.wait_for_timeout(1500)
            if W != 1920: await pg.close(); continue
            # 2. three players beside two: side tabs on one row, fields show their number, tooltip inside its panel
            await setup("Raise, two callers", ["K♠", "7♥", "2♦", "9♣", "4♠"])
            await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("document.querySelectorAll('.tabstrip .rtab').length === 2", timeout=300000); await pg.wait_for_timeout(2500)
            await pg.locator(".tabstrip .rtab-x", has_text="◫").first.click(); await pg.wait_for_timeout(1500)
            rows = await pg.evaluate("[...document.querySelectorAll('.tabs')].filter(e => e.offsetParent).map(e => new Set([...e.children].map(c => Math.round(c.getBoundingClientRect().top))).size)")
            print("side by side, rows of side tabs in each pane:", rows, "| labels:", await pg.locator(".tabs:visible").last.locator("button").all_inner_texts())
            if any(r != 1 for r in rows): bad.append("side tabs wrap")
            await pg.screenshot(path="/tmp/shots/side.png")
            pane = pg.locator(".pane-key, .w-1\\/2").last
            await pg.locator("[role=tab]:visible", has_text="Simplify").last.click(); await pg.wait_for_timeout(300)
            clipped = await pg.evaluate("[...document.querySelectorAll('input[type=number]')].filter(e => e.offsetParent && e.value).map(e => [e.getAttribute('aria-label')?.slice(0, 28), e.scrollWidth > e.clientWidth])")
            print("number fields (name, clipped):", clipped)
            if any(c[1] for c in clipped): bad.append("a number field clips")
            await pg.locator("[role=tab]:visible", has_text="Range details").last.click(); await pg.wait_for_timeout(500)
            svg = pg.locator(".panel:visible", has_text="Who has the stronger range").last.locator("svg").first; await svg.scroll_into_view_if_needed(); box = await svg.bounding_box()
            tip = None
            for f in (0.84, 0.8, 0.76, 0.72):  # the last stretch of the picture holds the names; the plot ends before it
                await pg.mouse.move(box["x"] + box["width"] * f, box["y"] + box["height"] * 0.5); await pg.wait_for_timeout(200)
                tip = await pg.evaluate("(() => { const t = [...document.querySelectorAll('.tip')].find(e => e.offsetParent); if (!t) return null; const r = t.getBoundingClientRect(); const p = t.closest('.panel').getBoundingClientRect(); return [Math.round(r.right - p.right), Math.round(p.left - r.left)]; })()")
                if tip: break
            print("chart tooltip at the far right: px past the panel's right, left edge:", tip)
            if not tip or tip[0] > 0 or tip[1] > 0: bad.append("tooltip leaves its panel")
            # 3. a node lock: the menu bar shows it, and the result gets the paired bars
            await pg.get_by_role("button", name="Back to one result").click(); await pg.wait_for_timeout(1000)
            await pg.locator("summary:visible", has_text="node lock").click(); await pg.wait_for_timeout(400)
            sl = pg.locator("details[open] input[type=range]:visible").first
            if await sl.count(): await sl.fill("100"); await pg.wait_for_timeout(200)
            lockbtn = pg.locator("details[open] button:visible", has_text="Lock").first
            if await lockbtn.count(): await lockbtn.click(); await pg.wait_for_timeout(1800)
            go = pg.locator("button.btn-solve:visible", has_text="Solve again")
            if await go.count():
                await go.first.click(); await pg.wait_for_timeout(350)
                print("node lock in the menu bar:", " ".join((await pg.locator(".solve-pill").inner_text()).split()) if await pg.locator(".solve-pill").count() else "NOT SHOWN", "| button height:", round((await pg.locator("button.btn-solve:visible").first.bounding_box())["height"]))
                await pg.wait_for_function("!document.querySelector('.solve-pill')", timeout=300000); await pg.wait_for_timeout(1500)
                await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await pg.wait_for_timeout(400)
                chart = pg.locator("[role=img][aria-label*='Normal play']:visible")
                print("average results chart:", await chart.first.get_attribute("aria-label") if await chart.count() else "NOT SHOWN")
                if not await chart.count(): bad.append("no chart after a lock")
                await pg.screenshot(path="/tmp/shots/lock-chart.png")
            else: print("node lock: could not set one up in this walk-through"); bad.append("lock not set up")
            # 4. the engine sound: where its energy sits
            await pg.evaluate(PATCH); btn = pg.get_by_role("button", name="Finished-solve sound")
            for _ in range(3):
                await btn.click(); await pg.wait_for_timeout(300); r = await pg.evaluate(BANDS)
                if r: print((await btn.inner_text()).strip(), json.dumps(r))
            print("page errors:", errs[:3]); await pg.close()
        print("faults:", bad or "none"); await b.close()
asyncio.run(main())
