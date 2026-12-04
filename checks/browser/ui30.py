import asyncio
from playwright.async_api import async_playwright
# A pasted three-player hand: its cards are tracked on the result without typing them.
HAND = """PokerStars Hand #240000000001:  Hold'em No Limit ($1/$2 USD) - 2026/11/30 20:00:00 ET
Table 'Pontiac' 6-max Seat #4 is the button
Seat 1: Anna ($200 in chips)
Seat 2: Ben ($200 in chips)
Seat 3: Hero ($200 in chips)
Seat 4: Dana ($200 in chips)
Seat 5: Eli ($200 in chips)
Seat 6: Fay ($200 in chips)
Eli: posts small blind $1
Fay: posts big blind $2
*** HOLE CARDS ***
Dealt to Hero [Kd Qd]
Anna: folds
Ben: folds
Hero: raises $4 to $6
Dana: calls $6
Eli: folds
Fay: calls $4
*** FLOP *** [Ks 7h 2d]
Fay: checks
Hero: bets $9
Dana: folds
Fay: folds
Uncalled bet ($9) returned to Hero
Hero collected $18 from pot
*** SUMMARY ***
Total pot $19 | Rake $1
Board [Ks 7h 2d]
"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
        await pg.get_by_role("button", name="Paste a hand history").click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("Hand history text").fill(HAND); await pg.wait_for_timeout(500)
        btn = pg.get_by_role("button", name="Load this hand")
        if await btn.count() == 0: btn = pg.locator("button:visible", has_text="Load").first
        await btn.click(); await pg.wait_for_timeout(2500)
        t = await pg.inner_text("body"); i = t.find("Loaded"); print("loader says:", " ".join(t[i:i+150].split()) if i >= 0 else "(no 'Loaded' text)")
        j = t.find("Three-player solver"); print("spot:", " ".join(t[j:j+120].split()) if j >= 0 else "(not a three-player spot)")
        # keep it quick: deal a turn and river so only the river is solved
        for c in ["9♣", "4♠"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2500)
        await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(3500)
        # a lock on a group of hands, three players
        await pg.locator("[role=tab]:visible", has_text="Range details").first.click(); await pg.wait_for_timeout(500)
        row = pg.locator("div.row[role=button]:visible").first; kind = (await row.inner_text()).split("\n")[0]
        await row.click(); await pg.wait_for_timeout(400)
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(300)
        btn = pg.get_by_role("button", name="hands shown").first
        print("three players, lock scope for", kind, ":", " ".join((await btn.inner_text()).split()), "| enabled:", await btn.is_enabled())
        await btn.click(); await pg.wait_for_timeout(300)
        boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
        for j in range(k): await boxes.nth(j).fill("100" if j == 0 else "0")
        await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(300)
        print("lock listed:", " ".join((await pg.locator("details:visible li").first.inner_text()).split())[:140])
        await pg.locator("button.btn-solve:visible", has_text="Solve").first.click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button')].some(e => e.offsetParent !== null && /With your locks/.test(e.textContent))", timeout=400000); await pg.wait_for_timeout(1500)
        print("after the lock solve,", kind, "row:", " ".join((await pg.locator("div.row[role=button]:visible").first.inner_text()).split())[:90])
        await pg.locator("button:visible", has_text="Normal strategy").first.click(); await pg.wait_for_timeout(800)
        await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await pg.wait_for_timeout(300)
        keys = pg.locator("button.key-btn:visible"); names = [" ".join(t.split()) for t in await keys.all_inner_texts()]
        await keys.last.click(); await pg.wait_for_timeout(400)
        faded = await pg.evaluate("() => [...document.querySelectorAll('.res-col [aria-label]')].filter(e => e.offsetParent !== null && e.classList.contains('opacity-20')).length")
        print("three players, colour key:", names, "| one action alone:", " ".join((await pg.locator("p[role=status]:visible", has_text="Only").inner_text()).split())[:120], "| faded squares:", faded)
        await pg.get_by_role("button", name="Show every action").click()
        panel = pg.locator("div.panel:visible", has=pg.get_by_role("heading", name="Your hand"))
        print("tracked on the result:", await panel.locator("input").input_value(), "|", " ".join((await panel.inner_text()).split())[:160])
        print("errors:", errs[:3]); await pg.screenshot(path="/tmp/c30.png"); await b.close()
asyncio.run(main())
