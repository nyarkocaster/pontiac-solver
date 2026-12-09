import asyncio, re
from playwright.async_api import async_playwright
# Practice on a prize-money solve: a three-handed tournament spot with one player out of the hand, solved for prize
# money with a bounty; the Practice button is there, the bar says what the grades are measured in, and a cost is
# written as a share of the prize pool, never in big blinds.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="3-handed").click(); await pg.wait_for_timeout(600)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♥", "9♠", "6♦", "4♣", "2♠"]: await pg.get_by_role("button", name=c, exact=True).click()
        tick = pg.locator("label:visible", has_text="Play for prize money, not chips").locator("input")
        await tick.first.check(); await pg.wait_for_timeout(400)
        await pg.locator("select[aria-label='Kind of bounty']:visible").select_option("pko"); await pg.wait_for_timeout(300)
        lab = flat(await pg.locator("label.field:visible", has_text="Bounty on").first.inner_text()); n = len(lab.split("Bounty on")[1].split(","))
        await pg.locator("input[aria-label^='The bounty on each player']:visible").fill(", ".join(["6"] * n)); await pg.wait_for_timeout(1500)
        print("players in the hand:", n, "| problems shown:", [flat(x) for x in await pg.locator("p.text-danger:visible").all_inner_texts()][:2])
        await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(2000)
        body = flat(await pg.locator("body").inner_text())
        print("solved for prize money:", "of the prize pool on average" in body, "| bounty note:", await pg.locator("[data-bounty-note]:visible").count() > 0)
        if "of the prize pool on average" not in body: bad.append("not a prize-money solve")
        if not await pg.locator("[data-bounty-note]:visible").count(): bad.append("no bounty note on the result")
        btn = pg.locator("button.btn-quiet:visible:text-is('Practice')").first
        print("Practice button:", await btn.count())
        if not await btn.count(): bad.append("no Practice button"); print("PROBLEMS:", bad); await b.close(); return
        await btn.click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act, [data-over]").first.wait_for(timeout=30000)
        print("basis:", flat(await P.locator("[data-basis]").inner_text()) if await P.locator("[data-basis]").count() else "missing")
        if not await P.locator("[data-basis]").count(): bad.append("no basis line")
        await P.get_by_label("When to stop and show the answer").select_option("always")
        seen = []
        for hand in range(8):
            for _ in range(14):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count():
                    seen.append(flat(await P.locator("[data-answer]").inner_text())[:230]); await pg.keyboard.press("Enter")
                else:
                    k = await P.locator("button.act:not([disabled])").count()
                    if k: await pg.keyboard.press(str(k if hand % 2 else 1))
                await pg.wait_for_timeout(200)
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        costly = [s for s in seen if re.match(r"(Slip|Mistake|Blunder)", s)]
        print("answers:", len(seen), "| a costly one:", costly[0] if costly else "none")
        sess = flat(await P.locator("[data-session]").inner_text()); print("session:", sess[:200])
        if any(re.search(r"\d bb\b", s) for s in seen) or re.search(r"Given up a decision [\d.]+ bb", sess): bad.append("a cost in big blinds on a prize-money solve")
        if costly and "of the prize pool" not in costly[0]: bad.append("cost not in prize-pool share")
        await pg.screenshot(path="/tmp/shots/practice_prize.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
