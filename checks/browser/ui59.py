import asyncio, re
from playwright.async_api import async_playwright
# "Which cards matter" with the cards grouped by kind: on a turn spot, after check and check, every river card is
# compared and the kinds table (pairs the board, third card of a suit, four to a straight, higher, middle, low)
# is shown with averages, each card counted once.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
        if await byhand.count(): await byhand.click()
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♥", "9♥", "6♦", "4♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(1500)
        for _ in range(2):
            await pg.locator(".res-grid button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        btn = pg.get_by_role("button", name="Compare every river card")
        print("at the river card:", await btn.count() == 1)
        if not await btn.count(): bad.append("not at a card"); print("PROBLEMS:", bad); await b.close(); return
        await btn.click()
        K = pg.locator("[data-kinds]")
        await K.wait_for(timeout=120000)
        rows = [flat(t) for t in await K.locator("tbody tr").all_inner_texts()]
        for r in rows: print("  ", r)
        counts = [int(re.search(r" (\d+) ", r + " ").group(1)) for r in rows]
        if sum(counts[:-1]) != counts[-1]: bad.append(f"cards counted {sum(counts[:-1])} of {counts[-1]}")
        names = " | ".join(rows)
        for want in ("Pairs the board", "Third card of a suit", "Higher than the board"):
            if want not in names: bad.append("missing kind: " + want)
        print("in a sentence:", flat(await K.locator("p").first.inner_text()))
        print("pairs:", await K.locator("tbody tr", has_text="Pairs the board").get_attribute("title"))
        hi = await K.locator("tbody tr", has_text="Higher than the board").get_attribute("title"); print("higher:", hi)
        if hi != "A♣ A♦ A♠": bad.append("higher than the board should be the three aces that are not hearts")
        await K.scroll_into_view_if_needed(); await pg.screenshot(path="/tmp/shots/card_kinds.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
