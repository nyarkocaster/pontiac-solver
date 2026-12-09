import asyncio, re
from playwright.async_api import async_playwright
# Practice filters: "Roll" shows a number at each decision; "close decisions only" deals hands whose two best plays at
# the first decision are within 3% of the pot; a hand that cost something comes back within a few hands, marked so.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
        if await byhand.count(): await byhand.click()
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♥", "9♠", "6♦", "4♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(1500)
        flat = lambda s: " ".join(s.split())
        await pg.locator("button.btn-quiet:visible:text-is('Practice')").first.click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act").first.wait_for(timeout=20000)
        await P.get_by_label("When to stop and show the answer").select_option("always")
        await P.get_by_text("Roll", exact=True).click(); await pg.wait_for_timeout(300)
        r = flat(await P.locator("[data-roll]").inner_text()) if await P.locator("[data-roll]").count() else ""
        print("roll:", r)
        if not re.match(r"Roll: \d+$", r): bad.append("no roll")
        async def finish():
            for _ in range(16):
                if await P.locator("[data-over]").count(): return
                if await P.locator("[data-continue]").count(): await pg.keyboard.press("Enter")
                elif await P.locator("button.act:not([disabled])").count(): await pg.keyboard.press("1")
                await pg.wait_for_timeout(150)
        await finish(); await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        # close decisions only
        await P.get_by_label("Which hands to deal").select_option("close"); await pg.wait_for_timeout(1500)
        gaps = []
        for hand in range(8):
            await P.locator("button.act").first.wait_for(timeout=20000)
            pot = float(re.search(r"Pot ([\d.]+)", flat(await P.locator(".felt").inner_text())).group(1))
            await pg.keyboard.press("1"); await P.locator("[data-answer]").wait_for(timeout=10000)
            cells = [flat(t) for t in await P.locator("[data-answer] tbody tr td:last-child").all_inner_texts()]
            other = sorted(float(c.split()[0]) for c in cells if c != "best")
            gaps.append(round(other[0] / pot * 100, 1) if other else 0.0)
            await finish(); await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        print("close decisions: the second-best play gives up, in percent of the pot:", gaps)
        if max(gaps) > 3.6: bad.append("a hand that is not close was dealt")
        await pg.screenshot(path="/tmp/shots/practice_filters.png")
        # missed hands come back
        await P.get_by_label("Which hands to deal").select_option("all"); await pg.wait_for_timeout(1200)
        backs = 0
        for hand in range(12):
            await P.locator("button.act, [data-over]").first.wait_for(timeout=20000)
            if await P.locator("[data-again]").count(): backs += 1
            for _ in range(16):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count(): await pg.keyboard.press("Enter")
                else:
                    n = await P.locator("button.act:not([disabled])").count()
                    if n: await pg.keyboard.press(str(n))
                await pg.wait_for_timeout(150)
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        due = await P.locator("[data-due]").inner_text() if await P.locator("[data-due]").count() else "0"
        print("hands that came back in 12:", backs, "| waiting to come back:", due)
        if backs < 2: bad.append("missed hands did not come back")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
