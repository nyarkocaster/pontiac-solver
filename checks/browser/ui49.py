import asyncio, re
from playwright.async_api import async_playwright
# The trainer on a two-player result: Practice deals hands through the solve, each decision is graded and priced,
# the answer shows what the solve does with the hand, the session count adds up, the keys work, the clock plays
# for a player who runs out of time, a costly play can be opened in the result, and Esc goes back.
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
        await pg.get_by_role("button", name="Practice", exact=True).click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act").first.wait_for(timeout=20000)
        txt = lambda loc: loc.inner_text()
        flat = lambda s: " ".join(s.split())
        print("first decision:", [flat(t) for t in await P.locator("button.act").all_inner_texts()])
        print("top bar:", flat(await P.locator("div").first.inner_text())[:260])
        await pg.screenshot(path="/tmp/shots/practice1.png")
        # stop after every decision: the answer names a grade, lists every play, and Enter carries on
        await P.get_by_label("When to stop and show the answer").select_option("always")
        await pg.keyboard.press("1"); await P.locator("[data-answer]").wait_for(timeout=10000)
        a = flat(await txt(P.locator("[data-answer]"))); print("answer:", a[:330])
        if not re.search(r"^(Best|Good|Slip|Mistake|Blunder)", a): bad.append("no grade")
        if "Gives up" not in a or "best" not in a: bad.append("answer table")
        await pg.screenshot(path="/tmp/shots/practice2.png")
        # play 25 hands on the keys, always the last play offered (the biggest bet or raise), to see mistakes priced
        grades = {}
        for hand in range(25):
            for _ in range(14):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(120); continue
                n = await P.locator("button.act:not([disabled])").count()
                if n:
                    await pg.keyboard.press(str(n if hand % 2 else 1)); await pg.wait_for_timeout(150)
                    if await P.locator("[data-answer] .badge").count():
                        g = await P.locator("[data-answer] .badge").first.inner_text(); grades[g] = grades.get(g, 0) + 1
                else: await pg.wait_for_timeout(150)
            if hand == 3: print("end of a hand:", flat(await txt(P.locator("[data-over]")))[:260]); await pg.screenshot(path="/tmp/shots/practice3.png")
            if not await P.locator("[data-over]").count(): bad.append(f"hand {hand} did not end"); break
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(200)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(200)
        s = flat(await txt(P.locator("[data-session]"))); print("grades seen:", grades); print("session:", s[:520])
        m = re.search(r"Hands (\d+) Decisions (\d+)", s)
        counts = [int(x) for x in re.findall(r"(?:Best|Good|Slip|Mistake|Blunder) (\d+)", s)[:5]]
        print("hands, decisions:", m.groups() if m else None, "| by grade:", counts)
        if not m or int(m.group(1)) < 24: bad.append("hands not counted")
        if m and sum(counts) != int(m.group(2)): bad.append("grades do not add up to the decisions")
        if not any(k in grades for k in ("Slip", "Mistake", "Blunder")): bad.append("no costly play seen in 25 hands of forced plays")
        await pg.screenshot(path="/tmp/shots/practice4.png")
        # the clock: with 10 seconds and no key pressed, the hand is played on for the player
        await P.get_by_label("Seconds for each decision").select_option("10")
        if await P.locator("[data-over]").count(): await pg.keyboard.press("Enter")
        await P.locator("button.act").first.wait_for(timeout=10000)
        before = int(re.search(r"Decisions (\d+)", flat(await txt(P.locator("[data-session]")))).group(1))
        await pg.wait_for_timeout(11500)
        s = flat(await txt(P.locator("[data-session]"))); after = int(re.search(r"Decisions (\d+)", s).group(1))
        print("clock: decisions", before, "->", after, "| out of time shown:", "Out of time" in s)
        if after <= before or "Out of time" not in s: bad.append("clock did not act")
        await P.get_by_label("Seconds for each decision").select_option("0")
        # a costly play opens in the result at its decision; Practice comes back with the count kept
        if await P.locator("[data-session] li button", has_text="Open").count():
            line = flat(await P.locator("[data-session] li").first.inner_text()); print("most costly:", line)
            await P.locator("[data-session] li button", has_text="Open").first.click(); await pg.wait_for_timeout(1500)
            print("back in the result:", await pg.locator("[data-practice]").count() == 0, "| action rows:", await pg.locator(".res-grid button.action-row:visible").count())
            if await pg.locator("[data-practice]").count(): bad.append("Open did not leave practice")
            await pg.screenshot(path="/tmp/shots/practice5.png")
            await pg.get_by_role("button", name="Practice", exact=True).click(); await P.locator("button.act, [data-over]").first.wait_for(timeout=10000)
            starts = await P.get_by_label("Where each hand starts").count(); print("can start at the decision on screen:", starts == 1)
            if starts: await P.get_by_label("Where each hand starts").select_option("true"); await pg.wait_for_timeout(1200); print("started part-way:", flat(await txt(P.locator(".felt")))[:160]); await pg.screenshot(path="/tmp/shots/practice6.png")
        # one hand every time: three deals all show it; a hand on the board is refused in words
        if await P.get_by_label("Where each hand starts").count(): await P.get_by_label("Where each hand starts").select_option("false"); await pg.wait_for_timeout(800)
        box = P.get_by_label("Always deal me this hand, like AhKd; empty for any hand")
        await box.fill("Js8s"); await box.press("Enter"); await pg.wait_for_timeout(1000)
        got = []
        for _ in range(3):
            for _ in range(12):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count(): await pg.keyboard.press("Enter")
                elif await P.locator("button.act:not([disabled])").count(): await pg.keyboard.press("1")
                await pg.wait_for_timeout(150)
            got.append(await pg.evaluate("() => [...document.querySelectorAll('[data-practice] .seat.ring-2 ~ div [aria-label], [data-practice] .seat ~ div [aria-label]')].slice(-2).map(e => e.getAttribute('aria-label')).join(' + ')"))
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(400)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        print("always Js8s:", got)
        if any(g != "J of spades + 8 of spades" for g in got): bad.append("fixed hand not dealt")
        await box.fill("KhQd"); await box.press("Enter"); await pg.wait_for_timeout(1000)
        print("a hand on the board:", flat(await P.locator("[role=alert]").inner_text())[:90] if await P.locator("[role=alert]").count() else "no message")
        if not await P.locator("[role=alert]").count(): bad.append("no message for a hand on the board")
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(500)
        if await pg.locator("[data-practice]").count(): bad.append("Esc did not close")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
