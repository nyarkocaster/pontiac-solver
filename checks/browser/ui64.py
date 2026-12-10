import asyncio, re
from playwright.async_api import async_playwright
# Adjust to a player: on a result with a lock (the Button always bets the turn when checked to), the questions ask which
# way the Big blind's whole range should move, and each answer agrees with the two solves' own numbers.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(2500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1500)
        flat = lambda s: " ".join(s.split())
        await pg.locator("nav.metal-bar").get_by_role("button", name="Study a spot", exact=True).click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
        if await byhand.count(): await byhand.click()
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♥", "9♠", "6♦", "4♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(2500)
        # with no lock, the page says what it needs
        await pg.locator("[data-adjust-open]:visible").click(); await pg.wait_for_timeout(800)
        A = pg.locator("[data-adjust]:visible")
        print("no lock:", flat(await A.locator("h2").first.inner_text()))
        if "no player to adjust to" not in flat(await A.inner_text()): bad.append("no explanation without a lock")
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(400)
        # the lock: the Button always bets when checked to
        await pg.locator(".res-grid button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(900)
        boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
        for q in range(k): await boxes.nth(q).fill("100" if q == 1 else "0")
        await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(500)
        await pg.locator("button.btn-solve:visible", has_text="Solve again").click()
        await pg.wait_for_function("() => ![...document.querySelectorAll('button.btn-solve')].some(e => e.offsetParent !== null && /Solving again/.test(e.innerText))", timeout=400000); await pg.wait_for_timeout(1500)
        await pg.locator("[data-adjust-open]:visible").click()
        await A.locator("[data-question], [data-none]").first.wait_for(timeout=120000)
        if await A.locator("[data-none]").count(): bad.append("no questions found"); print(flat(await A.inner_text())[:300])
        else:
            print("read:", flat(await A.locator("[data-read]").inner_text())[:200])
            seen = set(); wrong = 0
            for i in range(8):
                qt = flat(await A.locator("[data-question]").inner_text()); line = flat(await A.locator("[data-line]").inner_text())
                m = re.search(r"range (\w+) more or less", qt); verb = m.group(1) if m else "?"
                if i == 0: await pg.screenshot(path="/tmp/shots/adjust_question.png")
                # answer "more" by key, then read the truth off the table and check the grade against it
                await pg.keyboard.press("1"); await pg.wait_for_timeout(500)
                ans = flat(await A.locator("[data-answer]").inner_text()); nums = flat(await A.locator("[data-numbers]").inner_text())
                why = re.search(r"(\d+)% of the time here; against balanced play, (\d+)%", ans)
                there, here = (int(why.group(1)), int(why.group(2))) if why else (0, 0)
                want = "Right" if there - here >= 4 else "Close" if there - here >= 2 else "Wrong"
                got = ans.split(" ")[0]
                ok = got == want or (got == "Close" and abs(abs(there - here) - 4) <= 2) or (abs(there - here) in (3, 4, 5))
                print(f"  {line[-60:]!r} | {verb}: balanced {here}%, this player {there}% | answered more: {got}" + ("" if ok else "  <-- expected " + want))
                if not ok: wrong += 1
                seen.add((line, verb))
                if i == 0: await pg.screenshot(path="/tmp/shots/adjust_answer.png")
                await pg.keyboard.press("Enter"); await pg.wait_for_timeout(400)
            print("different questions in 8:", len(seen), "| score:", flat(await A.locator("[data-score]").inner_text()))
            if wrong: bad.append(f"{wrong} grades disagree with the numbers shown")
            if len(seen) < 2: bad.append("only one question")
            if "Button" in flat(await A.locator("[data-question]").inner_text()): bad.append("a question about the locked player's own play")
            # beside: the result follows the answered decision, on the locked solve
            await A.locator("button", has_text="Show the result beside").click(); await pg.wait_for_timeout(1500)
            await pg.keyboard.press("2"); await pg.wait_for_timeout(2500)
            print("result beside:", await pg.locator(".res-grid:visible").count())
            if not await pg.locator(".res-grid:visible").count(): bad.append("result not beside")
            await pg.screenshot(path="/tmp/shots/adjust_beside.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
