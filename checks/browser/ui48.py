# The 25 bb chart: sizes read from the file, close calls as either, and a never-reached decision marked.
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
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="25 bb", exact=True).first.click(); await pg.wait_for_timeout(800)
        await pg.get_by_role("button", name="Switch the table to 0.125 bb ante each").click(); await pg.wait_for_timeout(1500)
        sec = pg.locator("section.panel", has=pg.locator("h2.step-title", has_text="Before the flop"))
        rows = lambda: sec.locator(".action-row:visible").all_inner_texts()
        await sec.locator("details > summary", has_text="Solved chart").click(); await pg.wait_for_timeout(300)
        print("chart text:", " ".join((await sec.locator("details[open]").first.inner_text()).split())[:900])
        print("25 bb, first decision:", [" ".join(t.split())[:60] for t in await rows()])
        t = await sec.inner_text(); i = t.find("hands here are close calls"); print("close calls:", " ".join(t[max(0, i-12):i+60].split()))
        widths = lambda: pg.evaluate("""() => { const g = [...document.querySelectorAll('.tools-main .grid')].find(e => e.offsetParent !== null && e.children.length === 169); const c = g.children[1]; return [c.innerText, ...[...c.querySelectorAll('.flex > div')].map(d => d.style.width)]; }""")
        print("AKs before:", await widths())
        await sec.get_by_role("button", name="Close calls as").click(); await pg.wait_for_timeout(300)
        print("AKs as either:", await widths(), "| tip:", await pg.evaluate("""() => { const g = [...document.querySelectorAll('.tools-main .grid')].find(e => e.offsetParent !== null && e.children.length === 169); return g.children[1].title; }"""))
        await pg.screenshot(path="/tmp/ui48_either.png", full_page=True)
        await sec.get_by_role("button", name="Close calls as").click()
        # the open all-in is never used at 25 bb: the row says so and the decision behind it is marked
        await sec.locator(".action-row:visible", has_text="All-in").click(); await pg.wait_for_timeout(500)
        t = await sec.inner_text(); print("behind the open all-in:", "Never reached" in t, "|", [" ".join(x.split())[:50] for x in await rows()])
        await pg.screenshot(path="/tmp/ui48_never.png", full_page=True)
        await sec.locator("button.crumb", has_text="Start").click(); await pg.wait_for_timeout(300)
        # a line to the flop still carries both ranges and the right chips
        await sec.locator("button.action-go:visible", has_text="Raise to 2").click(); await pg.wait_for_timeout(400)
        print("facing the raise:", [" ".join(x.split())[:50] for x in await rows()])
        await sec.locator("button.action-go:visible", has_text="Call").click(); await pg.wait_for_timeout(1800)
        st = await sec.get_by_role("status").all_inner_texts(); print("line chosen:", [" ".join(x.split())[:170] for x in st])
        print("page errors:", errs if 'errs' in dir() else "")
        await b.close()
asyncio.run(main())
