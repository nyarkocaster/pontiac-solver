import asyncio, re
from playwright.async_api import async_playwright
# Three things from the second round of outside feedback:
# 1. one-click starts for a squeeze pot and a 4-bet pot (the first raiser raising again is new in the setup);
# 2. the bet-size fields take "e": the size that puts the stacks in with equal bets over the streets left;
# 3. "Which cards matter" also shows what the range is worth on every card, not only the chance to win.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
        # --- 1. six-handed cash: squeeze, then 4-bet
        await pg.get_by_role("button", name="Squeeze pot").click(); await pg.wait_for_timeout(600)
        t = flat(await pg.inner_text("body"))
        m = re.search(r"Cutoff raises to .{1,12}?\. Button calls\. Big blind 3-bets to .{1,12}?\. Cutoff calls\. Button folds to the raise\.", t)
        print("squeeze:", m.group(0) if m else t[t.find("raises to")-40:t.find("raises to")+200])
        if not m: bad.append("squeeze story")
        await pg.get_by_role("button", name="4-bet pot").click(); await pg.wait_for_timeout(600)
        t = flat(await pg.inner_text("body"))
        m = re.search(r"Cutoff raises to .{1,12}?\. Button 3-bets to .{1,12}?\. Cutoff 4-bets to .{1,12}?\. Button calls\.", t)
        print("4-bet:", m.group(0) if m else None)
        if not m: bad.append("4-bet story")
        print("solver chosen:", "Two players: exact solve" in t)
        sel = pg.get_by_label("CO answer to the raise"); print("CO's answer:", await sel.input_value(), "| size:", await pg.get_by_label("CO second raise size").input_value())
        await pg.screenshot(path="/tmp/shots/fourbet_start.png")
        # --- 2 and 3. heads-up tournament turn spot with geometric sizes
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
        if await byhand.count(): await byhand.click()
        await pg.get_by_role("button", name="4-bet pot").click(); await pg.wait_for_timeout(500)
        t = flat(await pg.inner_text("body")); m = re.search(r"Button raises to .{1,12}?\. Big blind 3-bets to .{1,12}?\. Button 4-bets to .{1,12}?\. Big blind calls\.", t)
        print("heads-up 4-bet:", m.group(0) if m else None)
        if not m: bad.append("heads-up 4-bet story")
        await pg.get_by_role("button", name="Raise and one call").click(); await pg.wait_for_timeout(400)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♥", "9♥", "6♦", "4♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        adv = pg.locator("label.field", has_text="Turn bets").locator("input")
        if not await adv.is_visible():
            for name in ("Bet sizes and accuracy", "More settings", "Advanced"):
                x = pg.get_by_text(name, exact=False).first
                if await x.count(): await x.click(); await pg.wait_for_timeout(300)
                if await adv.is_visible(): break
        await adv.fill("e"); await pg.locator("label.field", has_text="River bets").locator("input").fill("e, 50%")
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(1500)
        acts = [flat(x) for x in await pg.locator(".res-grid button.action-row:visible").all_inner_texts()]
        print("turn actions with 'e':", acts)
        if len([a for a in acts if " Bet " in a]) != 1: bad.append("one geometric turn bet expected")
        for _ in range(2):
            await pg.locator(".res-grid button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        await pg.get_by_role("button", name="Compare every river card").click()
        V = pg.locator("[data-card-value]:visible"); await V.wait_for(timeout=120000)
        await V.click(); await pg.wait_for_timeout(400)
        K = pg.locator("[data-kinds]:visible")
        head = flat(await K.locator("thead").inner_text()); print("kinds header:", head)
        if "Worth" not in head: bad.append("no value column")
        for r in await K.locator("tbody tr").all_inner_texts(): print("  ", flat(r))
        notes = [flat(x) for x in await pg.locator("ul.mt-3:visible li").all_inner_texts()]
        print("note:", notes[0] if notes else None)
        if not notes or not "Worth most" in notes[0]: bad.append("no value note")
        cells = [flat(x) for x in (await pg.locator("button.cell:visible").all_inner_texts())[:5]]; print("cards:", cells)
        await K.scroll_into_view_if_needed(); await pg.screenshot(path="/tmp/shots/card_values.png")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
