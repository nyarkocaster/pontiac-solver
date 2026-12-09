import asyncio, re
from playwright.async_api import async_playwright
# The difference view: with one result and no locks it says what to do; with a second result of the same spot on
# another board card it compares the same decision; with a lock it compares this result with and without it, and
# the totals table, the chart of changes and the list of hands that change most are filled in. Esc goes back.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        async def solve(cards):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_timeout(1500)
            await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null) && ![...document.querySelectorAll('button')].some(e => e.offsetParent !== null && /Stop/.test(e.innerText) && e.className.includes('solve'))", timeout=600000); await pg.wait_for_timeout(2500)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
        if await byhand.count(): await byhand.click()
        await solve(["K♥", "9♠", "6♦", "4♣"])
        D = pg.locator("[data-diff]:visible")
        await pg.locator("button:visible", has_text=re.compile(r"^Difference$")).first.click(); await pg.wait_for_timeout(800)
        print("one result, no locks:", flat(await D.inner_text())[:200])
        if "Nothing to compare with yet" not in await D.inner_text(): bad.append("no guidance with nothing to compare")
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(400)
        if await D.count(): bad.append("Esc did not close")
        # a second result: the same spot on another turn card
        await solve(["K♥", "9♠", "6♦", "A♣"])
        tabs = await pg.evaluate("() => [...document.querySelectorAll('.rtab')].map(e => e.innerText.split('\\n')[0].slice(0, 50))"); print("result tabs:", tabs)
        await pg.locator("button:visible", has_text=re.compile(r"^Difference$")).first.click(); await pg.wait_for_timeout(2500)
        opts = [flat(t) for t in await D.get_by_label("What to compare this decision with").locator("option").all_inner_texts()]; print("compare with:", opts)
        if not opts: bad.append("the other result is not offered")
        else:
            print("headline:", flat(await D.locator("[data-headline]").inner_text())[:260] if await D.locator("[data-headline]").count() else flat(await D.inner_text())[:260])
            print("totals:", flat(await D.locator("[data-totals]").inner_text())[:260] if await D.locator("[data-totals]").count() else "none")
            if not await D.locator("[data-totals]").count(): bad.append("no totals for the other result")
            n = await D.locator("[data-diffgrid] > button").count(); print("chart squares:", n, "| movers:", await D.locator("[data-movers] li").count())
            if n != 169: bad.append("chart")
            await pg.screenshot(path="/tmp/shots/diff_tabs.png")
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(400)
        # this result with a lock: the Button always bets when checked to
        await pg.locator(".res-grid button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(900)
        boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
        for q in range(k): await boxes.nth(q).fill("100" if q == 1 else "0")
        await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(500)
        await pg.locator("button.btn-solve:visible", has_text="Solve again").click()
        await pg.wait_for_function("() => ![...document.querySelectorAll('button.btn-solve')].some(e => e.offsetParent !== null && /Solving again/.test(e.innerText))", timeout=400000); await pg.wait_for_timeout(1500)
        await pg.locator("button:visible", has_text=re.compile(r"^Difference$")).first.click(); await pg.wait_for_timeout(2500)
        opts = [flat(t) for t in await D.get_by_label("What to compare this decision with").locator("option").all_inner_texts()]; print("compare with:", opts)
        if not any("this result" in o for o in opts): bad.append("the locked solve is not offered")
        else:
            await D.get_by_label("What to compare this decision with").select_option("own"); await pg.wait_for_timeout(2000)
            t = flat(await D.locator("[data-totals]").inner_text()); print("with the lock:", t[:240])
            print("headline:", flat(await D.locator("[data-headline]").inner_text())[:220])
            m = re.search(r"Bets and raises (\d+)% (\d+)%", t)
            if not m or abs(int(m.group(1)) - int(m.group(2))) < 20: bad.append("the lock to always bet does not show as a change in betting")
            print("movers:", [flat(x) for x in await D.locator("[data-movers] li").all_inner_texts()][:3])
            await D.get_by_label("Which play the chart shows the change in").select_option("call"); await pg.wait_for_timeout(400)
            await pg.screenshot(path="/tmp/shots/diff_lock.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
