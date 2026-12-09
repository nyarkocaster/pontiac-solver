import asyncio, re
from playwright.async_api import async_playwright
# Plays before the flop in hand review: a heads-up hand at 20 bb with no ante is pasted and solved; "Before the flop"
# prices the button's raise with AKo from the solved 20 bb no-ante chart. A 33 bb hand has no chart and says so.
HAND = """PokerStars Hand #250000000001: Hold'em No Limit ($0.50/$1.00 USD) - 2026/12/01 12:00:00 ET
Table 'Practice' 2-max Seat #1 is the button
Seat 1: Hero ($20 in chips)
Seat 2: Villain ($20 in chips)
Hero: posts small blind $0.50
Villain: posts big blind $1
*** HOLE CARDS ***
Dealt to Hero [Ah Kd]
Hero: raises $1 to $2
Villain: calls $1
*** FLOP *** [Ks 7h 2d]
Villain: checks
Hero: bets $1.30
Villain: calls $1.30
*** TURN *** [Ks 7h 2d] [9c]
Villain: checks
Hero: checks
*** RIVER *** [Ks 7h 2d 9c] [3s]
Villain: bets $4.50
Hero: calls $4.50
*** SHOW DOWN ***
Villain: shows [Qs Js] (high card King)
Hero: shows [Ah Kd] (a pair of Kings)
Hero collected $15.60 from pot
*** SUMMARY ***
Total pot $15.60 | Rake $0
Board [Ks 7h 2d 9c 3s]
Seat 1: Hero (button) (small blind) showed [Ah Kd] and won ($15.60)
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
        R = pg.locator("[data-prereview]")
        await R.wait_for(timeout=120000)
        t = flat(await R.inner_text()); print("before the flop:", t[:520])
        if "20 bb, no ante chart" not in t: bad.append("the chart is not named")
        if "Small blind" not in t and "Button" not in t: bad.append("no decision row")
        if not re.search(r"Raise to 2 \d+% \(-?\d+\.\d\d\)", t): bad.append("the raise is not priced")
        if "AKo" not in t: bad.append("hand class missing")
        await R.scroll_into_view_if_needed(); await pg.screenshot(path="/tmp/shots/prereview.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
