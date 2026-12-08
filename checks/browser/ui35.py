import asyncio
from playwright.async_api import async_playwright
# Nothing is limited to a short list where the solver can take more: typed three-player bet sizes and accuracy, any
# number of flops in the flop report, any hand count and size limit in the leak finder's controls, any opening size and
# re-raise in the heads-up preflop tool, and a seat that need not be marked as the player's own. About three minutes.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        pg = await (await b.new_context(viewport={"width": 1920, "height": 1080})).new_page(); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        est = lambda: pg.locator("aside p.hint.fact", has_text="memory").first.inner_text()
        async def setup(kind, cards):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
            await pg.get_by_role("button", name="Tournament").click(); await pg.wait_for_timeout(300)
            await pg.get_by_role("button", name=kind).click(); await pg.wait_for_timeout(800)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(3000)
        # 1. three players, typed sizes: the estimate follows them, and the solve offers exactly those bets
        await setup("Raise, two callers", ["K♠", "7♥", "2♦", "9♣", "4♠"])
        sel = pg.locator("label.field", has_text="Bet sizes").locator("select"); print("presets:", [o.split(":")[0] for o in await sel.locator("option").all_inner_texts()])
        before = " ".join((await est()).split())
        await sel.select_option("own"); await pg.get_by_label("Three-player river bets").fill("20%, 50%, 110%, 200%"); await pg.get_by_label("Most raises a street").fill("4")
        await pg.get_by_label("Accuracy (% of pot)").fill("0.05"); await pg.wait_for_timeout(3500)
        print("estimate, preset:", before[:90]); print("estimate, typed :", " ".join((await est()).split())[:90])
        await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("[...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=300000); await pg.wait_for_timeout(2000)
        print("first decision offers:", [" ".join(t.split()) for t in await pg.locator("button.action-row:visible").all_inner_texts()])
        print("accuracy line:", " ".join((await pg.locator("p.text-xs.text-muted:visible").first.inner_text()).split())[:110])
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
        await pg.get_by_label("Three-player river bets").fill("banana"); await pg.wait_for_timeout(3500)
        print("a size that cannot be read:", await pg.locator("aside .text-danger:visible").all_inner_texts(), "| Solve off:", await pg.get_by_role("button", name="Solve this spot").is_disabled())
        await sel.select_option("std"); await pg.get_by_label("Accuracy (% of pot)").fill("")
        # 2. no seat marked: still solvable, nobody called You
        await setup("Raise and one call", ["K♠", "7♥", "2♦", "9♣", "4♠"])
        await pg.get_by_role("button", name="You", exact=True).first.click(); await pg.wait_for_timeout(2500)
        print("no seat marked | Solve on:", not await pg.get_by_role("button", name="Solve this spot").is_disabled(), "| a 'You' anywhere in the summary:", "You" in await pg.locator("aside").inner_text())
        # 3. flop report: any number
        await pg.locator("summary", has_text="Compare many flops").click(); await pg.wait_for_timeout(400)
        n = pg.get_by_label("How many flops, any number"); print("flop report, most it can do:", await n.get_attribute("max"))
        await n.fill("13"); await pg.wait_for_timeout(300); print("  typed 13:", " ".join((await pg.locator("p.hint", has_text="Solves this same preflop spot").inner_text()).split())[:60])
        await n.fill("99999"); await pg.wait_for_timeout(300); print("  typed 99999 becomes:", await n.input_value())
        await n.fill("3"); await pg.wait_for_timeout(200); await pg.get_by_role("button", name="Run the flop report").click()
        await pg.wait_for_function("document.querySelectorAll('table tbody tr').length >= 3 && ![...document.querySelectorAll('button')].some(b => b.innerText.includes('Stop and keep'))", timeout=400000)
        print("  ran 3 flops, rows:", await pg.locator("table:visible tbody tr").count())
        # 4. heads-up before the flop, a stack with no chart: another opening size and a typed re-raise reach the solver
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(600)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click()
        await pg.get_by_role("button", name="30 bb", exact=True).first.click(); await pg.wait_for_timeout(800)
        await pg.get_by_label("Another opening size in big blinds").fill("2.2"); await pg.get_by_role("button", name="Add", exact=True).click(); await pg.wait_for_timeout(200)
        await pg.get_by_label("Re-raise size as a multiple of the raise").fill("4.5")
        async with pg.expect_request(lambda r: "preflop" in r.url and r.method == "POST", timeout=20000) as req:
            await pg.get_by_role("button", name="Estimate", exact=True).click()
        print("preflop tool sends:", (await req.value).post_data[:160])
        print("errors:", errs[:3]); await b.close()
asyncio.run(main())
