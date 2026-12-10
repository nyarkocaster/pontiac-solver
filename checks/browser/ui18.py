import asyncio
from playwright.async_api import async_playwright
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1600, "height": 900}, permissions=["clipboard-read", "clipboard-write"])
        pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        # tournament heads-up, short stack: a fast flop
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up").click(); await pg.wait_for_timeout(600)
        ta = pg.locator("textarea[aria-label$=' range']").first
        await pg.locator("button.mini", has_text="Edit on the grid").first.click(); await pg.wait_for_timeout(300)
        await pg.locator("[role=dialog] button.cell", has_text="72o").click(); await pg.locator("[role=dialog]").get_by_role("button", name="Done").click()
        painted = await ta.input_value()
        await pg.get_by_role("button", name="Save this range").first.click()
        await pg.get_by_placeholder("Name for this range").fill("Test wide range"); await pg.get_by_role("button", name="Save", exact=True).click(); await pg.wait_for_timeout(300)
        print("saved note:", await pg.locator("span[role=status]", has_text="Test wide range").count() == 1)
        # turn start: four cards
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♠", "7♥", "2♦", "9♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2500)
        print("estimate for a turn start:", " ".join((await pg.locator("aside p.hint.fact").first.inner_text()).split()))
        await pg.get_by_role("button", name="My spots").click()
        await pg.get_by_placeholder("Name for the setup on screen").fill("HU 25bb turn K72-9"); await pg.get_by_role("button", name="Save this setup").click(); await pg.wait_for_timeout(1200)
        # reload: setup and range still there?
        await pg.reload(); await pg.wait_for_timeout(2500); await pg.screenshot(path="/tmp/u_reload.png"); print("errs after reload", errs[:3])
        t = await pg.inner_text("body")
        ta = pg.locator("textarea[aria-label$=' range']").first
        print("after reload: heads-up tournament kept:", await pg.locator("button.pill-on", has_text="Heads-up").count() == 1, "| painted range kept:", (await ta.input_value()) == painted, "| board cards kept:", await pg.locator(".deck-on").count())
        opts = await pg.locator("select[aria-label^='Load a saved range']").first.locator("option").all_inner_texts()
        print("saved range offered:", [o for o in opts if "Test wide" in o])
        await pg.get_by_role("button", name="My spots").click(); await pg.wait_for_timeout(300)
        print("saved setup listed:", await pg.locator("button", has_text="HU 25bb turn K72-9").count() == 1)
        await pg.get_by_role("button", name="My spots").click()
        await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_selector("button.action-row:visible", timeout=300000); await pg.wait_for_timeout(1200)
        tiles = await pg.locator("nav.action-bar .tile").all_inner_texts(); print("line starts at:", tiles[0].replace("\n", " "), "| board tiles:", await pg.locator("nav.action-bar .bcard:not(.bcard-empty)").count())
        await pg.locator("button.chip", has_text="all hands here").click(); await pg.wait_for_timeout(400)
        clip = await pg.evaluate("navigator.clipboard.readText()"); print("copied all:", clip[:90], "| note:", await pg.locator("span[role=status].text-accent").first.inner_text())
        chips = pg.locator("button.chip"); n = await chips.count()
        await chips.nth(n - 1).click(); await pg.wait_for_timeout(400)
        print("copied last action:", (await pg.evaluate("navigator.clipboard.readText()"))[:90])
        await pg.get_by_placeholder("e.g. AhKd").fill("AhQd"); await pg.get_by_role("button", name="Track").click(); await pg.wait_for_timeout(1200)
        r = pg.locator("button.chip", has_text="Roll"); print("roll shown:", await r.count(), (await r.locator("xpath=..").inner_text()) if await r.count() else "")
        await pg.keyboard.press("1"); await pg.wait_for_timeout(1000); await pg.keyboard.press("1"); await pg.wait_for_timeout(1200)
        print("after two checks:", (await pg.locator("h2.font-display:visible").first.inner_text()).split("\n")[0])
        await pg.screenshot(path="/tmp/u_turn.png")
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.get_by_role("button", name="My spots").click(); await pg.wait_for_timeout(300)
        print("recent list:", await pg.locator("section.panel ul").nth(1).locator("li").all_inner_texts())
        print(errs[:3]); await b.close()
asyncio.run(main())
