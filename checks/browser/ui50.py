import asyncio, re
from playwright.async_api import async_playwright
# The trainer against an opponent who does not play balanced: the Button is locked to always bet the turn when
# checked to, Practice offers that opponent, every answer carries a second grade against balanced play, the session
# counts the adjustments found, and switching to balanced play takes the second grade away.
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
        # the Button's decision after a check: lock it to always bet
        await pg.locator(".res-grid button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(900)
        boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
        for q in range(k): await boxes.nth(q).fill("100" if q == 1 else "0")
        await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(500)
        await pg.locator("button.btn-solve:visible", has_text="Solve again").click()
        await pg.wait_for_function("() => ![...document.querySelectorAll('button.btn-solve')].some(e => e.offsetParent !== null && /Solving again/.test(e.innerText))", timeout=400000); await pg.wait_for_timeout(1500)
        await pg.locator("button.btn-quiet:visible:text-is('Practice')").first.click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act").first.wait_for(timeout=20000)
        foe = P.get_by_label("How the other player plays")
        print("opponent choices:", [flat(t) for t in await foe.locator("option").all_inner_texts()], "| chosen:", await foe.input_value())
        if await foe.input_value() != "locked": bad.append("the locked opponent is not the default")
        await P.get_by_label("When to stop and show the answer").select_option("always")
        seen = {}; texts = set(); bets_after_check = 0; checks = 0
        for hand in range(30):
            for _ in range(14):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count():
                    if await P.locator("[data-balanced]").count():
                        t = flat(await P.locator("[data-balanced]").inner_text()); g = t.replace("Against balanced play ", "").split(" ")[0]; seen[g] = seen.get(g, 0) + 1; texts.add(re.sub(r"[\d.]+ bb", "N bb", t)[:150])
                    else: bad.append("an answer without the balanced line")
                    await pg.keyboard.press("Enter"); await pg.wait_for_timeout(150)
                    log = flat(await P.locator(".felt ol").inner_text())
                    continue
                names = [flat(t) for t in await P.locator("button.act:not([disabled])").all_inner_texts()]
                if names:
                    # check when checking is free, otherwise raise when there is a raise, to try the adjustment
                    pick = next((i for i, n in enumerate(names) if "Check" in n), None)
                    if pick is None: pick = next((i for i, n in enumerate(names) if "Raise" in n), 1 if hand % 2 else 0)
                    if "Check" in names[pick] and len(await P.locator(".felt ol li").all_inner_texts()) == 0: checks += 1
                    await pg.keyboard.press(str(pick + 1)); await pg.wait_for_timeout(200)
                else: await pg.wait_for_timeout(150)
            if not await P.locator("[data-over]").count(): bad.append(f"hand {hand} did not end"); break
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(250)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(250)
        print("balanced grades seen:", seen)
        for t in sorted(texts)[:8]: print("   ", t)
        s = flat(await P.locator("[data-session]").inner_text()); print("session:", s[:330])
        adj = await P.locator("[data-adjust]").count(); print("adjustments line:", flat(await P.locator("[data-adjust]").inner_text()) if adj else "none")
        if not seen: bad.append("no balanced grades")
        await pg.screenshot(path="/tmp/shots/practice_foe.png")
        # against balanced play there is no second grade
        if await P.locator("[data-over]").count() == 0:
            for _ in range(14):
                if await P.locator("[data-over]").count(): break
                await pg.keyboard.press("Enter" if await P.locator("[data-continue]").count() else "1"); await pg.wait_for_timeout(200)
        await foe.select_option("base"); await pg.wait_for_timeout(1200)
        await P.locator("button.act").first.wait_for(timeout=10000)
        await pg.keyboard.press("1"); await P.locator("[data-answer]").wait_for(timeout=10000)
        print("against balanced play, second grade shown:", await P.locator("[data-balanced]").count() > 0)
        if await P.locator("[data-balanced]").count(): bad.append("second grade shown against balanced play")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
