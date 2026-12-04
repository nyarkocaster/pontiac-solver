import asyncio
from playwright.async_api import async_playwright
# Three players: several lock sets on one result, switched between without solving again.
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
        import time
        acts = lambda: pg.evaluate("""() => [...document.querySelectorAll('button.action-row')].filter(e => e.offsetParent !== null).map(e => e.innerText.split(String.fromCharCode(10)).slice(1).join(' '))""")
        chips = lambda: pg.evaluate("""() => [...document.querySelectorAll('.set-chip')].filter(e => e.offsetParent !== null).map(e => (e.getAttribute('aria-pressed') === 'true' ? '[' : '') + e.innerText.trim().split(String.fromCharCode(10))[0] + (e.getAttribute('aria-pressed') === 'true' ? ']' : ''))""")
        async def lock(first_pct):
            if not await pg.get_by_role("button", name="Add this lock").is_visible(): await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(900)
            boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
            for q in range(k): await boxes.nth(q).fill(str(first_pct) if q == 0 else (str(100 - first_pct) if q == 1 else "0"))
            await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(500)
        async def solve_set():
            await pg.locator("button.btn-solve:visible", has_text="Solve again").click(); await pg.wait_for_timeout(1500)
            await pg.wait_for_function("() => ![...document.querySelectorAll('button')].some(e => e.offsetParent !== null && /Solving again/.test(e.innerText)) && ![...document.querySelectorAll('.set-chip')].some(e => e.disabled)", timeout=600000); await pg.wait_for_timeout(1500)
        print("normal:", await acts())
        await lock(100); await solve_set(); print("set 1:", await chips(), await acts())
        await pg.locator("button.set-add:visible").click(); await pg.wait_for_timeout(1500)
        await lock(0); await solve_set(); print("set 2:", await chips(), await acts())
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(500)
        await pg.locator("button:visible", has_text="Always ").nth(2).click()
        await pg.wait_for_function("() => /: it costs/.test(document.body.innerText)", timeout=600000); await pg.wait_for_timeout(1500)
        print("set 3:", await chips())
        await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await pg.wait_for_timeout(400)
        for name in ("Lock set", "Lock set 2", "Always", "Lock set"):
            t0 = time.time(); await pg.locator(".set-chip:visible", has_text=name).first.click()
            await pg.wait_for_function("() => ![...document.querySelectorAll('.set-chip')].some(e => e.disabled)", timeout=60000); await pg.wait_for_timeout(900)
            print(f"picked {name!r} in {time.time()-t0:.1f}s:", await chips(), await acts())
        await pg.locator("button.set-chip:visible", has_text="Normal strategy").click(); await pg.wait_for_timeout(900)
        print("normal again:", await chips(), await acts())
        await pg.screenshot(path="/tmp/ui47_sets.png")
        print("page errors:", errs)
        await b.close()
asyncio.run(main())
