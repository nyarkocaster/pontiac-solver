import asyncio
from playwright.async_api import async_playwright
# Three players: squares picked by hand for a lock, one play with every hand, one more bet size at a decision.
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
        # 1. squares picked by hand become a group a lock can cover
        await pg.locator("button:visible", has_text="Pick squares").first.click(); await pg.wait_for_timeout(300)
        cells = pg.locator("[data-cell]:visible"); n = await cells.count(); print("grid squares:", n)
        b0 = await cells.nth(2).bounding_box(); b1 = await cells.nth(5).bounding_box()
        await pg.mouse.move(b0["x"]+b0["width"]/2, b0["y"]+b0["height"]/2); await pg.mouse.down()
        await pg.mouse.move(b1["x"]+b1["width"]/2, b1["y"]+b1["height"]/2, steps=8); await pg.mouse.up(); await pg.wait_for_timeout(300)
        await cells.nth(16).click(); await pg.wait_for_timeout(300)
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(300)
        btn = pg.get_by_role("button", name="hands shown").first
        print("lock scope after picking 5 squares:", " ".join((await btn.inner_text()).split()), "| enabled:", await btn.is_enabled())
        t = await pg.inner_text("body"); i = t.find("picked"); print("says:", " ".join(t[max(0,i-60):i+60].split()) if i >= 0 else "(no 'picked' text)")
        await pg.screenshot(path="/tmp/ui43_pick.png")
        await pg.locator("button:visible", has_text="Clear").first.click(); await pg.wait_for_timeout(200)
        print("after Clear, scope enabled:", await btn.is_enabled())
        await pg.locator("button:visible", has_text="Picking squares").first.click()
        # 2. one play with every hand, priced
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(500)
        ab = pg.locator("button:visible", has_text="Always ").first; print("preset:", " ".join((await ab.inner_text()).split()))
        await ab.click()
        await pg.wait_for_function("() => /: it costs/.test(document.body.innerText)", timeout=300000); await pg.wait_for_timeout(1500)
        t = await pg.inner_text("body"); i = t.find(": it costs"); print("cost:", " ".join(t[max(0,i-40):i+260].split()))
        await pg.screenshot(path="/tmp/ui43_preset.png")
        print("second strategy is called:", await pg.evaluate("() => [...document.querySelectorAll('.seg-on')].filter(e => e.offsetParent !== null).map(e => e.innerText.trim()).filter(t => /Simplified|Vs |locks/.test(t))"))
        body = await pg.inner_text("body"); print("says habit anywhere it should not:", [w for w in ("vs habit", "habit applied", "Against the habit", "against this player") if w in body])
        # back to the normal strategy
        await pg.locator("button:visible", has_text="Normal strategy").first.click(); await pg.wait_for_timeout(1200)
        # 3. one more bet size at this decision, solved here
        acts = lambda: pg.evaluate('''() => [...document.querySelectorAll('button.action-row')].filter(e => e.offsetParent !== null).map(e => e.innerText.split(String.fromCharCode(10)).slice(0,3).join(' '))''')
        print("actions before:", await acts())
        await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await pg.wait_for_timeout(300)
        sm = pg.locator("details:visible > summary", has_text="size for")
        print("add-a-size panels:", await sm.count())
        await sm.first.scroll_into_view_if_needed(); await sm.first.click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("New bet size in percent of the pot").fill("150"); await pg.wait_for_timeout(300)
        t = await pg.inner_text("body"); i = t.find("= bet"); print("size reads:", " ".join(t[i:i+40].split()))
        await pg.screenshot(path="/tmp/ui43_size.png")
        await pg.get_by_role("button", name="Solve here, replacing this result").click()
        await pg.wait_for_timeout(1500)
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(3500)
        print("actions after solving here:", await acts())
        # and one after a check, in a new tab
        await pg.locator("button.action-row:visible").first.click(); await pg.wait_for_timeout(1500)
        print("after a check:", await acts())
        sm = pg.locator("details:visible > summary", has_text="size for")
        if not await pg.get_by_label("New bet size in percent of the pot").is_visible(): await sm.first.click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("New bet size in percent of the pot").fill("40"); await pg.wait_for_timeout(300)
        await pg.get_by_role("button", name="Solve in a new tab").click(); await pg.wait_for_timeout(2500)
        await pg.wait_for_function("() => !/Solving with the new size/.test(document.body.innerText)", timeout=600000); await pg.wait_for_timeout(4000)
        print("tabs:", await pg.evaluate("() => [...document.querySelectorAll('.rtab')].map(e => e.innerText.split('\\n')[0].slice(0, 60))"))
        print("actions in the new tab:", await acts())
        await pg.screenshot(path="/tmp/ui43_newtab.png")
        print("page errors:", errs)
        await b.close()
asyncio.run(main())
