import asyncio, json, time, urllib.request
from playwright.async_api import async_playwright
# Three-player flop start (tournament stacks, so it solves quickly): a turn card from the solve's sample, a card outside
# it solved exactly, and the result hidden behind another tab and brought back.
def call(cmd, args=None):
    r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765/" + cmd, data=json.dumps(args or {}).encode(), method="POST")); return json.loads(r.read())
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        crumbs = lambda: pg.locator("nav.action-bar:visible").evaluate("e => e.innerText.replace(/\\s+/g, ' ')")
        async def spot(cards):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
            await pg.get_by_role("button", name="Tournament").click(); await pg.wait_for_timeout(300)
            await pg.get_by_role("button", name="Raise, two callers").click(); await pg.wait_for_timeout(800)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(4000)
            t = await pg.inner_text("body"); i = t.find("Three-player solver"); est = " ".join(t[i:i+170].split())
            n = await pg.locator(".tabstrip .rtab").count(); t0 = time.time()
            await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n || (n === 0 && [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null))", arg=n, timeout=1500000); await pg.wait_for_timeout(3000)
            return est, time.time() - t0
        est, secs = await spot(["K♠", "7♥", "2♦"]); print("flop:", est, f"| solved in {secs:.0f}s")
        for _ in range(3): await pg.keyboard.press("1"); await pg.wait_for_timeout(2500)
        left = pg.locator(".res-col:visible").first
        print("picker in the left column:", await left.locator("h2", has_text="Deal the turn").count() == 1, "| in the sample:", await left.locator("button.deck-btn:not([disabled]):not(.deck-extra)").count(), "| outside it:", await left.locator("button.deck-extra:not([disabled])").count())
        await pg.screenshot(path="/tmp/c29_picker.png")
        await left.locator("button.deck-btn:not([disabled]):not(.deck-extra)").first.click(); await pg.wait_for_timeout(3500)
        print("a card from the sample:", await crumbs())
        print("   chart on the turn fits:", await pg.evaluate("() => { const g = [...document.querySelectorAll('.res-col')].filter(e => e.offsetParent !== null)[0].querySelector('.grid'); return g.getBoundingClientRect().bottom < innerHeight; }"))
        await pg.keyboard.press("Backspace"); await pg.wait_for_timeout(2500)
        t0 = time.time(); await left.locator("button.deck-extra:not([disabled])").first.click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=900000); await pg.wait_for_timeout(2500)
        print(f"a card outside the sample, solved exactly in {time.time()-t0:.0f}s:", await crumbs())
        await pg.screenshot(path="/tmp/c29_exact.png")
        # a second result, so the flop result is hidden and put aside; then back
        await spot(["K♠", "7♥", "2♦", "9♣", "4♠"])
        for i in range(40):
            st = call("mw_status")
            if len(st) == 2 and st[0][2]: break
            await pg.wait_for_timeout(1000)
        print("flop result hidden. slots (id, bytes, put aside):", st)
        await pg.locator(".tabstrip .rtab").first.click()
        for i in range(60):
            st = call("mw_status")
            if len(st) == 2 and not st[0][2] and st[0][1] > 0 and st[1][2]: break
            await pg.wait_for_timeout(1000)
        await pg.wait_for_timeout(2500)
        print("flop result shown again. slots:", st, "|", await crumbs())
        await pg.keyboard.press("1"); await pg.wait_for_timeout(2500); print("   one action on from there:", await crumbs())
        await pg.keyboard.press("Home"); await pg.wait_for_timeout(2500); print("   Home:", await crumbs())
        print("errors:", errs[:3]); await b.close()
asyncio.run(main())
