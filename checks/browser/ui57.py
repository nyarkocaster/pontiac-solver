import asyncio, re
from playwright.async_api import async_playwright
# From a reviewed hand to practice: a heads-up hand is pasted and solved, the review lists the decisions, and
# "Practice" on a row opens Practice at that decision with that hand, dealt every time.
HAND = """PokerStars Hand #250000000001: Hold'em No Limit ($0.50/$1.00 USD) - 2026/12/01 12:00:00 ET
Table 'Practice' 2-max Seat #1 is the button
Seat 1: Hero ($30 in chips)
Seat 2: Villain ($30 in chips)
Hero: posts small blind $0.50
Villain: posts big blind $1
*** HOLE CARDS ***
Dealt to Hero [Ah Kd]
Hero: raises $1.50 to $2.50
Villain: calls $1.50
*** FLOP *** [Ks 7h 2d]
Villain: checks
Hero: bets $1.65
Villain: calls $1.65
*** TURN *** [Ks 7h 2d] [9c]
Villain: checks
Hero: checks
*** RIVER *** [Ks 7h 2d 9c] [3s]
Villain: bets $5.50
Hero: calls $5.50
*** SHOW DOWN ***
Villain: shows [Qs Js] (high card King)
Hero: shows [Ah Kd] (a pair of Kings)
Hero collected $19.30 from pot
*** SUMMARY ***
Total pot $19.30 | Rake $0
Board [Ks 7h 2d 9c 3s]
Seat 1: Hero (button) (small blind) showed [Ah Kd] and won ($19.30)
Seat 2: Villain (big blind) showed [Qs Js] and lost
"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
        await pg.get_by_role("button", name="Paste a hand history").click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("Hand history text").fill(HAND); await pg.wait_for_timeout(500)
        btn = pg.get_by_role("button", name="Load this hand")
        if await btn.count() == 0: btn = pg.locator("button:visible", has_text="Load").first
        await btn.click(); await pg.wait_for_timeout(2500)
        solve = pg.get_by_role("button", name="Solve this spot")
        print("solve button enabled:", await solve.is_enabled(), "|", [flat(x) for x in await pg.locator("p.text-danger:visible").all_inner_texts()][:2])
        anyway = pg.locator("label:visible", has_text="Solve anyway").locator("input")
        if await anyway.count(): print("bigger than the free memory here: ticking Solve anyway"); await anyway.check(); await pg.wait_for_timeout(300)
        await solve.click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=900000); await pg.wait_for_timeout(4000)
        rows = pg.locator("[data-practice-row]")
        await rows.first.wait_for(timeout=120000)
        n = await rows.count(); print("review rows with Practice:", n)
        streets = [flat(t)[:60] for t in await pg.locator("tr:has([data-practice-row])").all_inner_texts()]; print("rows:", streets)
        await rows.nth(n - 1).click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act, [data-over], [role=alert]").first.wait_for(timeout=60000)
        hand_box = await P.get_by_label("Always deal me this hand, like AhKd; empty for any hand").input_value()
        start = await P.get_by_label("Where each hand starts").input_value() if await P.get_by_label("Where each hand starts").count() else "none"
        print("opens with hand:", hand_box, "| starts at the decision on screen:", start, "| alerts:", [flat(t) for t in await P.locator("[role=alert]").all_inner_texts()])
        if hand_box != "AhKd": bad.append("hand not carried over")
        if start != "true": bad.append("does not start at the reviewed decision")
        felt = flat(await P.locator(".felt").inner_text()); print("table:", felt[:120])
        cards = len(await P.locator(".felt [aria-label]:not([aria-label='empty card slot'])").all())
        acts = [flat(t) for t in await P.locator("button.act").all_inner_texts()]; print("board cards:", cards, "| plays:", acts)
        got = []
        for _ in range(3):
            for _ in range(10):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count(): await pg.keyboard.press("Enter")
                elif await P.locator("button.act:not([disabled])").count(): await pg.keyboard.press("1")
                await pg.wait_for_timeout(200)
            got.append(await pg.evaluate("() => [...document.querySelectorAll('[data-practice] .seat ~ div [aria-label]')].slice(-2).map(e => e.getAttribute('aria-label')).join(' + ')"))
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(400)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        print("hands dealt:", got)
        if any(g != "A of hearts + K of diamonds" for g in got): bad.append("another hand was dealt")
        await pg.screenshot(path="/tmp/shots/practice_from_review.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
