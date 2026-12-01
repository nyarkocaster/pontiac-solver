import asyncio, sys, time
from playwright.async_api import async_playwright
# How the app feels: every wait on the backend is timed, and while one lasts the page is checked ten times a second
# for a visible sign that it is working (a status line, the bar under the menu, a progress bar). Prints each kind of
# call with its longest wait and how much of that wait showed a sign; any wait over 0.4 s with none is a fault.
# A two-player and a three-player tournament spot are solved and walked through, so it takes about two minutes.
SPY = """() => { const log = (window.__calls = []); const quiet = /progress|memory|status|estimate|preview/; const real = window.fetch;
  const sign = () => [...document.querySelectorAll('[role=status],[role=progressbar],.busy-bar,[aria-busy=true]')].some(e => e.offsetParent !== null || e.classList.contains('busy-bar') && getComputedStyle(e).opacity !== '0');
  window.fetch = async (u, o) => { const cmd = String(u).split('/').pop(); if (!String(u).includes(':8765') || quiet.test(cmd)) return real(u, o);
    const rec = { cmd, t0: performance.now(), ms: 0, ticks: 0, shown: 0 }; log.push(rec);
    const iv = setInterval(() => { rec.ticks++; if (sign()) rec.shown++; }, 100);
    try { return await real(u, o); } finally { clearInterval(iv); rec.ms = performance.now() - rec.t0; } }; }"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500); await pg.evaluate(SPY)
        shot = lambda n: pg.screenshot(path=f"/tmp/shots/{n}.png")
        async def setup(kind, cards):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
            await pg.get_by_role("button", name="Tournament").click(); await pg.wait_for_timeout(300)
            await pg.get_by_role("button", name=kind).click(); await pg.wait_for_timeout(800)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(2500)
        async def solve(name):
            n = await pg.locator(".tabstrip .rtab").count()
            await pg.get_by_role("button", name="Solve this spot").click(); await pg.wait_for_timeout(1200); await shot(name + "-solving")
            for wait in (0, 6000, 12000):
                await pg.wait_for_timeout(wait); pill = pg.locator(".solve-pill")
                if await pill.count(): print(f"   {name}, in the menu bar: {' '.join((await pill.inner_text()).split())} | on the page: {' '.join((await pg.locator('[role=progressbar]:visible').first.locator('xpath=following-sibling::p[1]').inner_text()).split())[:110]}")
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n || (n === 0 && [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null))", arg=n, timeout=900000)
            await pg.wait_for_timeout(2500); await shot(name + "-result")
        async def walk(name):
            for i in range(3):
                rows = pg.locator("button.action-row:visible")
                if await rows.count() == 0: break
                await rows.last.click(); await pg.wait_for_timeout(120); await shot(f"{name}-step{i}-at120ms"); await pg.wait_for_timeout(1500)
            for tab in ["Range details", "Overview"]:
                t = pg.get_by_role("tab", name=tab).or_(pg.get_by_role("button", name=tab, exact=True)).first
                if await t.count(): await t.click(); await pg.wait_for_timeout(1200)
        await setup("Raise and one call", ["K♠", "7♥", "2♦"]); await solve("two"); await walk("two")
        await setup("Raise, two callers", ["K♠", "7♥", "2♦", "9♣", "4♠"]); await solve("three"); await walk("three")
        save = pg.get_by_role("button", name="Save to library").locator("visible=true").first
        if await save.count(): await save.click(); await pg.wait_for_timeout(2500)
        await pg.get_by_role("button", name="Library").first.click(); await pg.wait_for_timeout(1500); await shot("library")
        op = pg.get_by_role("button", name="Open", exact=True).first
        if await op.count(): await op.click(); await pg.wait_for_timeout(200); await shot("library-opening"); await pg.wait_for_timeout(6000)
        calls = await pg.evaluate("window.__calls"); by = {}
        for c in calls:
            d = by.setdefault(c["cmd"], {"n": 0, "max": 0, "ticks": 0, "shown": 0, "blind": 0}); d["n"] += 1; d["max"] = max(d["max"], c["ms"]); d["ticks"] += c["ticks"]; d["shown"] += c["shown"]
            if c["ms"] > 400 and c["shown"] == 0: d["blind"] += 1
        print(f"{'call':28} {'times':>5} {'longest':>9} {'sign shown':>11} {'waits with no sign':>19}")
        for k, d in sorted(by.items(), key=lambda kv: -kv[1]["max"]):
            print(f"{k:28} {d['n']:5} {d['max']/1000:8.2f}s {('%d%%' % (100*d['shown']/d['ticks'])) if d['ticks'] else '-':>11} {d['blind']:19}")
        print("faults:", sum(d["blind"] for d in by.values()), " page errors:", errs[:3]); await b.close()
asyncio.run(main())
