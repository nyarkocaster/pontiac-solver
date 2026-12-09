import asyncio
from playwright.async_api import async_playwright
# Three players: Practice deals three hands through the solve, the two other players act as the solve does, every
# decision is graded and priced, a folded player is shown as folded, and the count adds up.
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
    import re
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        ctx = await b.new_context(viewport={"width": 1600, "height": 900}); pg = await ctx.new_page(); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
        await pg.get_by_role("button", name="Paste a hand history").click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("Hand history text").fill(HAND); await pg.wait_for_timeout(500)
        btn = pg.get_by_role("button", name="Load this hand")
        if await btn.count() == 0: btn = pg.locator("button:visible", has_text="Load").first
        await btn.click(); await pg.wait_for_timeout(2500)
        # start on the turn, so a river card is dealt in every hand that gets there
        await pg.get_by_role("button", name="9♣", exact=True).click(); await pg.wait_for_timeout(2500)
        await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=900000); await pg.wait_for_timeout(3000)
        flat = lambda s: " ".join(s.split())
        await pg.locator("button.btn-quiet:visible:text-is('Practice')").first.click()
        P = pg.locator("[data-practice]")
        await P.locator("button.act, [data-over]").first.wait_for(timeout=60000)
        print("play as:", [flat(t) for t in await P.get_by_label("Which player to play").locator("option").all_inner_texts()])
        print("seats shown:", [flat(t) for t in await P.locator(".plate").all_inner_texts()])
        if await P.locator(".plate").count() != 3: bad.append("three seats expected")
        await pg.screenshot(path="/tmp/shots/practice3p_1.png")
        await P.get_by_label("When to stop and show the answer").select_option("always")
        grades = {}; ends = set(); folded_seen = False; rivers = 0; first_answer = ""
        for hand in range(16):
            for _ in range(16):
                if await P.locator("[data-over]").count(): break
                if await P.locator("[data-continue]").count():
                    if not first_answer: first_answer = flat(await P.locator("[data-answer]").inner_text()); await pg.screenshot(path="/tmp/shots/practice3p_2.png")
                    g = await P.locator("[data-answer] .badge").first.inner_text(); grades[g] = grades.get(g, 0) + 1
                    await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300); continue
                n = await P.locator("button.act:not([disabled])").count()
                if n:
                    names = [flat(t) for t in await P.locator("button.act").all_inner_texts()]
                    # never fold: check or call, and now and then the biggest bet
                    pick = next((i for i, x in enumerate(names) if "Check" in x or "Call" in x), 0)
                    if hand % 4 == 3: pick = n - 1
                    await pg.keyboard.press(str(pick + 1)); await pg.wait_for_timeout(350)
                else: await pg.wait_for_timeout(250)
                if "folded" in flat(await P.locator(".plate").first.inner_text()) or await P.locator(".plate", has_text="folded").count(): folded_seen = True
            if not await P.locator("[data-over]").count(): bad.append(f"hand {hand} did not end"); break
            e = flat(await P.locator("[data-over] b").first.inner_text()); ends.add(re.sub(r"[\$\d.]+( bb)?", "N", e))
            if "River" in flat(await P.locator(".felt").inner_text()) or len(await P.locator(".felt [aria-label]:not([aria-label='empty card slot'])").all()) == 5: rivers += 1
            if hand == 2: await pg.screenshot(path="/tmp/shots/practice3p_3.png")
            await pg.keyboard.press("Enter"); await pg.wait_for_timeout(400)
            if await P.locator("[data-continue]").count() and await P.locator("[data-over]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(400)
        print("an answer:", first_answer[:300])
        print("grades:", grades); print("ends:", sorted(ends)); print("a folded seat was shown:", folded_seen, "| hands that reached the river:", rivers)
        s = flat(await P.locator("[data-session]").inner_text()); print("session:", s[:300])
        m = re.search(r"(\d+) hands .*?Decisions (\d+)", s); counts = [int(x) for x in re.findall(r"(?:Best|Good|Slip|Mistake|Blunder) (\d+)", s)[:5]]
        if not m or int(m.group(1)) < 15 or sum(counts) != int(m.group(2)): bad.append("count")
        if not grades: bad.append("no grades")
        if rivers == 0: bad.append("no hand reached the river")
        # another seat
        await P.get_by_label("Which player to play").select_option("0"); await pg.wait_for_timeout(1500)
        await P.locator("button.act, [data-over]").first.wait_for(timeout=30000)
        print("as the first seat:", [flat(t) for t in await P.locator(".plate").all_inner_texts()])
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(500)
        if await pg.locator("[data-practice]").count(): bad.append("Esc did not close")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
