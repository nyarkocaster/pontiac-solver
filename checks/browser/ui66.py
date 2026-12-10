import asyncio, os, sys
from playwright.async_api import async_playwright
# Library packs: a folder of sweep output is added by its path (a folder of packs adds each), the flops are listed with
# cards and bet shares, filters narrow them, a flop opens as a result at once, a turn card solves, and the flop
# opened from a pack does not show up among the saved solves. Run the dev server with an empty PONTIAC_LIBRARY.
PACK = sys.argv[1] if len(sys.argv) > 1 else "/tmp/pack/library_1210"
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        nav = lambda name: pg.locator("nav.metal-bar").get_by_role("button", name=name, exact=True)
        await nav("Library").click(); await pg.wait_for_timeout(600)
        await pg.locator("[data-tab=packs]").click(); await pg.wait_for_timeout(300)
        await pg.locator("[data-folder]").fill("/tmp/no-such-folder"); await pg.locator("[data-addfolder]").click(); await pg.wait_for_timeout(500)
        msg = flat(await pg.locator("[role=alert]:visible").first.inner_text()) if await pg.locator("[role=alert]:visible").count() else ""; print("wrong folder:", msg)
        if "not found" not in msg: bad.append("no message for a folder that is not there")
        await pg.locator("[data-folder]").fill(PACK); await pg.locator("[data-addfolder]").click(); await pg.wait_for_timeout(1200)
        packs = [flat(t) for t in await pg.locator("[data-packs] li").all_inner_texts()]; print("packs:", packs)
        if len(packs) < 2: bad.append("a folder of packs did not add each pack")
        await pg.locator("[data-packs] button", has_text="50 flops ready").first.click(); await pg.wait_for_timeout(400)
        P = pg.locator("[data-pack]"); print("pack:", flat(await P.locator("h2").inner_text()))
        n = await P.locator("[data-flops] button").count(); print("flops listed:", n)
        if n != 50: bad.append(f"{n} flops listed, not 50")
        await P.get_by_role("button", name="Paired", exact=True).click(); await pg.wait_for_timeout(300)
        k = await P.locator("[data-flops] button").count(); print("paired:", k)
        if not 0 < k < n: bad.append("the paired filter did nothing")
        await P.get_by_role("button", name="Paired or not", exact=True).click()
        await pg.screenshot(path="/tmp/shots/packs.png")
        await P.locator("[data-flop=AcKd6d]").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=60000); await pg.wait_for_timeout(1200)
        rows = [flat(t) for t in await pg.locator(".res-grid button.action-row:visible").all_inner_texts()]; print("opened, first decision:", rows)
        tabs = await pg.evaluate("() => [...document.querySelectorAll('.rtab')].map(e => e.innerText.split('\\n')[0].slice(0, 80))"); print("tab:", tabs)
        await pg.screenshot(path="/tmp/shots/pack_result.png")
        # check, check, then a turn card: solved on the spot
        for _ in range(2):
            await pg.locator(".res-grid button.action-row:visible", has_text="Check").first.click(); await pg.wait_for_timeout(1200)
        body = flat(await pg.locator(".res-grid:visible").first.inner_text()); print("after check, check:", body[:160])
        card = pg.locator("button:visible", has_text="7").filter(has_text="♠").first
        if await card.count():
            await card.click()
            try:
                await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=120000); await pg.wait_for_timeout(800)
                print("turn solved, decision:", [flat(t) for t in await pg.locator(".res-grid button.action-row:visible").all_inner_texts()][:3])
            except Exception: bad.append("the turn did not solve")
        else: print("(no turn card button found by this test; skipped)")
        await nav("Library").click(); await pg.wait_for_timeout(600)
        await pg.locator("[data-tab=saved]").click(); await pg.wait_for_timeout(400)
        saved = await pg.locator("li.panel").count(); print("saved solves listed:", saved)
        if saved: bad.append("a flop opened from a pack shows among the saved solves")
        print("page errors:", errs); print("PROBLEMS:", bad or "none")
        await b.close()
asyncio.run(main())
