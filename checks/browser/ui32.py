import asyncio, time
from playwright.async_api import async_playwright
# Hand review on a three-player result: a pasted hand with three players to the flop is priced decision by decision.
HAND = """PokerStars Hand #240000000002:  Hold'em No Limit ($1/$2 USD) - 2026/12/01 20:00:00 ET
Table 'Pontiac' 6-max Seat #4 is the button
Seat 1: Anna ($200 in chips)
Seat 2: Ben ($200 in chips)
Seat 3: Hero ($44 in chips)
Seat 4: Dana ($46 in chips)
Seat 5: Eli ($200 in chips)
Seat 6: Fay ($50 in chips)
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
Dana: calls $9
Fay: folds
*** TURN *** [Ks 7h 2d] [9c]
Hero: checks
Dana: bets $12
Hero: calls $12
*** RIVER *** [Ks 7h 2d 9c] [4s]
Hero: checks
Dana: checks
*** SHOW DOWN ***
Hero: shows [Kd Qd] (a pair of Kings)
Dana: mucks hand
Hero collected $58 from pot
*** SUMMARY ***
Total pot $61 | Rake $3
Board [Ks 7h 2d 9c 4s]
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
        await btn.click(); await pg.wait_for_timeout(4000)
        t = await pg.inner_text("body"); j = t.find("Three-player solver"); print("spot:", " ".join(t[j:j+150].split()))
        t0 = time.time(); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=1500000); await pg.wait_for_timeout(4000)
        print(f"solved in {time.time()-t0:.0f}s. tabs on the side:", await pg.locator(".res-col:visible [role=tab]").all_inner_texts())
        tab = pg.locator("div.bg-surface:visible", has=pg.get_by_role("heading", name="Your hand, decision by decision"))
        print("intro:", " ".join((await tab.locator("p.fact").first.inner_text()).split()))
        for row in await tab.locator("tbody tr").all(): print("   row:", " | ".join(" ".join(c.split()) for c in await row.locator("td").all_inner_texts()))
        for n in await tab.locator("p:visible").all_inner_texts():
            n = " ".join(n.split())
            if n.startswith("The review stops") or n.startswith("On the"): print("  ", n)
        print("   no page scroll:", await pg.evaluate("() => [...document.querySelectorAll('.bg-paper.h-full')].filter(e => e.offsetParent !== null).map(e => e.scrollHeight <= e.clientHeight + 1)"))
        await pg.screenshot(path="/tmp/c32.png")
        go = pg.get_by_role("button", name="turn exactly and go on")
        if await go.count():
            print("offer:", await go.inner_text()); t0 = time.time(); await go.click()
            await pg.wait_for_function("() => ![...document.querySelectorAll('button')].some(b => b.offsetParent !== null && /Solving that turn/.test(b.innerText))", timeout=900000); await pg.wait_for_timeout(3000)
            print(f"after the exact turn solve ({time.time()-t0:.0f}s):")
            tab = pg.locator("div.bg-surface:visible", has=pg.get_by_role("heading", name="Your hand, decision by decision"))
            for row in await tab.locator("tbody tr").all(): print("   row:", " | ".join(" ".join(c.split()) for c in await row.locator("td").all_inner_texts()))
            for n in await tab.locator("p:visible").all_inner_texts():
                n = " ".join(n.split())
                if n.startswith(("The review stops", "On the", "The turn and river", "Each of your")): print("  ", n[:300])
            await pg.screenshot(path="/tmp/c32b.png")
        if await tab.locator("tbody tr").count():
            await tab.locator("tbody tr").last.get_by_role("button", name="Show").click(); await pg.wait_for_timeout(15000)
            print("Show on the last row:", await pg.locator("nav.action-bar:visible").evaluate("e => e.innerText.replace(/\\s+/g, ' ')"))
        print("errors:", errs[:3]); await b.close()
asyncio.run(main())
