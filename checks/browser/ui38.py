import asyncio
from playwright.async_api import async_playwright
# Before the flop inside Study a spot, heads-up: the page follows the play action by action on the solved chart, an
# action that reaches a flop fills both ranges and moves on to the board, the seat-by-seat form is one click away, a
# stack with no chart offers the estimate, a three-seat table is unchanged, and the old tools tab is gone.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await (await b.new_context(viewport={"width": 1600, "height": 900})).new_page(); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1200)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        await pg.get_by_role("button", name="Tools").first.click(); await pg.wait_for_timeout(400)
        gone = await pg.get_by_role("tab", name="Heads-up, limps and raises").count() == 0
        print("tools tab removed:", gone, "| tabs:", await pg.get_by_role("tab").all_inner_texts())
        if not gone: bad.append("old tab still there")
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(600)
        h = lambda: pg.locator("h2.step-title", has_text="Before the flop").inner_text()
        print("six seats:", " ".join((await h()).split()), "| line follower shown:", await pg.locator(".action-row:visible").count() > 0)
        await pg.screenshot(path="/tmp/shots/flow0.png")
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="20 bb", exact=True).first.click(); await pg.wait_for_timeout(800)
        sec0 = pg.locator("section.panel", has=pg.locator("h2.step-title", has_text="Before the flop"))
        print("big-blind ante:", " ".join((await sec0.locator(".tools-side .panel").first.inner_text()).split())[:150])
        await pg.get_by_role("button", name="Switch the table to 0.125 bb ante each").click(); await pg.wait_for_timeout(1500)
        print("ante now:", await pg.locator("label.field", has_text="Antes").locator("select").input_value())
        print("heads-up, 20 bb:", " ".join((await h()).split()))
        sec = pg.locator("section.panel", has=pg.locator("h2.step-title", has_text="Before the flop"))
        print("status:", " ".join((await sec.locator(".tools-side .panel").first.inner_text()).split())[:200])
        rows = lambda: sec.locator(".action-row:visible").all_inner_texts()
        print("first decision:", await sec.locator("h2:visible").nth(1).inner_text(), "|", [" ".join(t.split())[:60] for t in await rows()])
        await pg.screenshot(path="/tmp/shots/flow1.png", full_page=True)
        # limp, then the big blind's check goes to the flop
        await sec.locator("button.action-go:visible", has_text="Limp").click(); await pg.wait_for_timeout(500)
        r2 = await rows(); print("after the limp:", [" ".join(t.split())[:70] for t in r2])
        idx = [i for i, t in enumerate(r2) if t.strip().startswith("Check")][0]
        if "pick the flop" not in r2[idx]: bad.append("check is not marked as going to the flop")
        await sec.locator("button.action-go:visible", has_text="Check").click(); await pg.wait_for_timeout(1800)
        st = await sec.get_by_role("status").all_inner_texts(); print("line chosen:", [" ".join(t.split())[:150] for t in st])
        if not st: bad.append("no line-chosen message")
        await pg.screenshot(path="/tmp/shots/flow2.png", full_page=True)
        aside = " ".join((await pg.locator("aside").first.inner_text()).split()); print("summary:", aside[:260])
        y = await pg.evaluate("document.getElementById('board-step').getBoundingClientRect().top"); print("board step on screen at y =", round(y))
        if not (0 <= y <= 900): bad.append("board step not scrolled into view")
        # by hand is one click away, and back
        await pg.get_by_role("button", name="Set the actions and ranges by hand instead").click(); await pg.wait_for_timeout(400)
        print("by hand:", " ".join((await h()).split()), "| seat cards:", await sec.locator("select:visible").count() > 0)
        await pg.get_by_role("button", name="Follow the preflop line instead").click(); await pg.wait_for_timeout(400)
        # a stack with no chart: the estimate
        await pg.get_by_role("button", name="30 bb", exact=True).first.click(); await pg.wait_for_timeout(800)
        print("30 bb:", " ".join((await sec.locator(".tools-side .panel").first.inner_text()).split())[:170])
        await sec.get_by_role("button", name="Estimate").click()
        await pg.wait_for_function("() => document.querySelectorAll('button.action-go').length > 1", timeout=600000); await pg.wait_for_timeout(1000)
        print("estimate gives:", [" ".join(t.split())[:50] for t in await rows()])
        if not await rows(): bad.append("estimate gave no actions")
        # three seats: unchanged
        await pg.get_by_role("button", name="3-handed").click(); await pg.wait_for_timeout(500)
        print("3-handed:", " ".join((await h()).split()), "| follower shown:", await sec.locator(".action-row:visible").count() > 0)
        print("errors:", errs[:3]); 
        if errs: bad.append("page errors")
        print("faults:", bad or "none"); await b.close()
asyncio.run(main())
