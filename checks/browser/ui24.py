import asyncio
from playwright.async_api import async_playwright
# Three-player result: the table drawing, the takeaway and the notebook (shared with two-player results).
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}, permissions=["clipboard-read", "clipboard-write"]); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        async def solve(quick, cards, extra=()):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(300)
            for x in extra: await pg.get_by_role("button", name=x).click()
            await pg.get_by_role("button", name=quick).click(); await pg.wait_for_timeout(700)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(2500)
            n = await pg.locator(".tabstrip .rtab").count()
            await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n || (n === 0 && [...document.querySelectorAll('nav.action-bar')].some(e => e.offsetParent !== null))", arg=n, timeout=600000); await pg.wait_for_timeout(2000)
        scroll = lambda: pg.evaluate("() => [...document.querySelectorAll('.bg-paper.h-full')].filter(e => e.offsetParent !== null).map(e => [e.scrollHeight <= e.clientHeight + 1, e.scrollWidth <= e.clientWidth + 1])")
        await solve("Raise, two callers", ["K♠", "7♥", "2♦", "9♣", "4♠"])
        take = pg.locator("div.panel:visible", has_text="Takeaway").locator("textarea")
        first = await take.input_value(); print("takeaway at the start:", first)
        # the table is on from the start; hiding it shows the three boxes, showing it brings it back
        await pg.get_by_role("button", name="Hide the table").click(); await pg.wait_for_timeout(400)
        print("table hidden, boxes shown:", await pg.locator("text=Pot now").first.is_visible())
        await pg.get_by_role("button", name="Show the table").click(); await pg.wait_for_timeout(500)
        print("table:", await pg.locator("[role=img][aria-label^='Table:']:visible").get_attribute("aria-label"))
        print("   no page scroll (down, across):", await scroll())
        await pg.screenshot(path="/tmp/z_table3.png")
        # play the first action and write the takeaway for the new point
        await pg.locator("button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        print("table after one action:", await pg.locator("[role=img][aria-label^='Table:']:visible").get_attribute("aria-label"))
        await pg.get_by_role("button", name="Write it for this point").click(); await pg.wait_for_timeout(300)
        second = await take.input_value(); print("takeaway there:", second)
        await pg.get_by_role("button", name="Save to notebook").click(); await pg.wait_for_timeout(300)
        await pg.screenshot(path="/tmp/z_table3_b.png")
        await pg.reload(); await pg.wait_for_timeout(1500)
        print("table setting after reload:", await pg.evaluate("localStorage.getItem('pontiac.table3')"), "| notes stored:", await pg.evaluate("JSON.parse(localStorage.getItem('ns-notebook')).length"))
        # a two-player result reads the same notebook and adds to it
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up").click(); await pg.wait_for_timeout(600)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♠", "7♥", "2♦", "9♣", "4♠"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_selector("button:visible:has-text('Notebook')", timeout=300000); await pg.wait_for_timeout(2500)
        print("two-player Notebook button:", " ".join((await pg.locator("button:visible", has_text="Notebook").first.inner_text()).split()))
        await pg.get_by_role("button", name="Save to notebook").first.click(); await pg.wait_for_timeout(300)
        await pg.locator("button:visible", has_text="Notebook").first.click(); await pg.wait_for_timeout(400)
        notes = await pg.locator("aside[aria-label=Notebook] li p").all_inner_texts()
        print("drawer notes:", len(notes)); [print("  -", n[:110]) for n in notes]
        await pg.get_by_role("button", name="Copy all").click(); await pg.wait_for_timeout(300)
        print("copy all:", len(await pg.evaluate("navigator.clipboard.readText()")), "characters")
        await pg.locator("aside[aria-label=Notebook] button", has_text="Delete").first.click(); await pg.wait_for_timeout(300)
        print("after deleting one:", await pg.locator("aside[aria-label=Notebook] li").count(), "| stored:", await pg.evaluate("JSON.parse(localStorage.getItem('ns-notebook')).length"))
        await pg.screenshot(path="/tmp/z_notebook.png")
        print(errs[:3]); await b.close()
asyncio.run(main())
