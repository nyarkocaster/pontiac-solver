import asyncio, re
from playwright.async_api import async_playwright
# Practice on the solved preflop charts (the Practice page): a hand and a decision are dealt, a play is graded by the chart's own
# values, a costly play stops with the table of plays and comes back a few hands later, the count adds up, the seat
# and decision filters hold, and the missed hands are still waiting after a reload.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        async def open_it():
            await pg.locator("nav.metal-bar").get_by_role("button", name="Practice", exact=True).click(); await pg.wait_for_timeout(400)
            await pg.get_by_role("tab", name="Preflop charts").click(); await pg.wait_for_timeout(1200)
        await open_it()
        D = pg.locator("[data-chartdrill]")
        await D.locator("button.cd-act").first.wait_for(timeout=15000)
        print("charts offered:", [flat(t) for t in await D.locator("[role=group] button").all_inner_texts()])
        print("first question:", flat(await D.locator("[data-situation]").inner_text()), "|", [flat(t) for t in await D.locator("button.cd-act").all_inner_texts()])
        await pg.screenshot(path="/tmp/shots/chartdrill1.png")
        # always fold (or check): plenty of costly plays; each stops with the answer
        stops = 0; again = 0; situations = set()
        for k in range(60):
            if await D.locator("[data-continue]").count():
                stops += 1
                if stops == 1:
                    a = flat(await D.locator("[data-answer]").inner_text()); print("an answer:", a[:300]); await pg.screenshot(path="/tmp/shots/chartdrill2.png")
                    if not re.search(r"^(Slip|Mistake|Blunder)", a) or "Gives up" not in a: bad.append("answer")
                await pg.keyboard.press("Enter"); await pg.wait_for_timeout(80); continue
            situations.add(flat(await D.locator("[data-situation]").inner_text()))
            if await D.locator("text=back again").count(): again += 1
            await pg.keyboard.press("1"); await pg.wait_for_timeout(80)
        s = flat(await D.locator("[data-session]").inner_text()); print("session:", s[:420])
        m = re.search(r"Decisions (\d+)", s); counts = [int(x) for x in re.findall(r"(?:Best|Good|Slip|Mistake|Blunder) (\d+)", s)[:5]]
        due = int(await D.locator("[data-due]").inner_text())
        print("decisions:", m.group(1), "| by grade:", counts, "| stops:", stops, "| came back:", again, "| waiting:", due, "| kinds of decision seen:", len(situations))
        if sum(counts) != int(m.group(1)): bad.append("count")
        if stops == 0: bad.append("always folding never cost anything")
        if again == 0: bad.append("no missed hand came back")
        if len(situations) < 3: bad.append("too few kinds of decision")
        # the big blind only, later decisions only
        await D.get_by_label("Which seat to practice").select_option("Big blind"); await D.get_by_label("Which decisions to practice").select_option("later"); await pg.wait_for_timeout(300)
        seen = set()
        for k in range(25):
            if await D.locator("[data-continue]").count(): await pg.keyboard.press("Enter"); await pg.wait_for_timeout(60); continue
            seen.add(flat(await D.locator("[data-situation]").inner_text())); n = await D.locator("button.cd-act").count(); await pg.keyboard.press(str(n)); await pg.wait_for_timeout(60)
        print("big blind, later decisions:", sorted(seen))
        if any(not x.startswith("Big blind") or "after a limp" in x or "facing a raise to 2" == x[10:] for x in seen): bad.append("filter let another decision through")
        await pg.screenshot(path="/tmp/shots/chartdrill3.png")
        # the second chart opens, and the missed hands of the first are kept
        if await D.locator("[role=group] button").count() > 1:
            await D.locator("[role=group] button").nth(1).click(); await pg.wait_for_timeout(1200)
            print("second chart:", flat(await D.locator("p.text-xs").first.inner_text())[:150], "| waiting:", await D.locator("[data-due]").inner_text())
        await pg.reload(); await pg.wait_for_timeout(1200); await open_it()
        await D.locator("button.cd-act, [data-continue]").first.wait_for(timeout=15000)
        kept = int(await D.locator("[data-due]").inner_text()); print("after a reload, waiting to come back:", kept)
        if kept == 0: bad.append("missed hands not kept")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
