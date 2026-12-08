import asyncio, json, urllib.request
from playwright.async_api import async_playwright
def status():
    r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765/slots_status", data=b"{}", method="POST")); return json.loads(r.read())
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        pg = await b.new_page(viewport={"width": 1920, "height": 1080}); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        async def solve(cards):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(300)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(2000)
            small = pg.get_by_role("button", name="Make it smaller: one bet size per street")
            if await small.count(): await small.click(); await pg.wait_for_timeout(2500); print("  made smaller ->", " ".join((await pg.locator("aside p.hint.fact").last.inner_text()).split()))
            await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(1500)
        board = lambda: pg.evaluate("() => [...document.querySelectorAll('nav.action-bar')].filter(e => e.offsetParent !== null).map(n => [...n.querySelectorAll('.bcard:not(.bcard-empty)')].map(c => c.textContent).join(' '))")
        await solve(["K♠", "7♥", "2♦"])
        print("one result: tab strip shown:", await pg.locator(".tabstrip").count(), "| boards on screen:", await board(), "| slots:", status())
        await solve(["9♣", "8♣", "4♦"])
        tabs = await pg.locator(".tabstrip .rtab-name").all_inner_texts()
        print("two results: tabs:", tabs, "| boards on screen:", await board()); await pg.wait_for_timeout(1500); print("   slots (id, bytes in memory, parked):", status())
        await pg.keyboard.press("1"); await pg.wait_for_timeout(900)
        await pg.locator(".tabstrip .rtab-name").first.click(); await pg.wait_for_timeout(1500)
        print("switched to first: boards:", await board(), "| slots:", status())
        await pg.keyboard.press("1"); await pg.wait_for_timeout(1500)
        print("   after an action in tab 1 (it came back from disk): actor:", (await pg.locator("h2.font-display:visible").first.inner_text()).split("\n")[0], "| slots:", status())
        await pg.locator(".tabstrip .rtab-name").nth(1).click(); await pg.wait_for_timeout(1200)
        print("back to second: it kept its place in the line:", await pg.locator("nav.action-bar:visible button.tile").count() - 1, "step(s)")
        await pg.locator(".tabstrip button[aria-label^='Show']").first.click(); await pg.wait_for_timeout(2000)
        print("side by side: boards on screen:", await board(), "| slots:", status())
        r = await pg.evaluate("() => [...document.querySelectorAll('.bg-paper.h-full')].filter(e => e.offsetParent !== null).map(e => [e.getBoundingClientRect().width|0, e.scrollHeight <= e.clientHeight + 1])")
        print("   panes (width, fits without page scroll):", r)
        await pg.screenshot(path="/tmp/v_split.png")
        # keyboard goes to the pane last clicked
        panes = pg.locator("nav.action-bar:visible")
        before = [await panes.nth(i).locator("button.tile").count() for i in range(2)]
        await pg.locator(".res-grid:visible").nth(0).click(position={"x": 5, "y": 5}); await pg.keyboard.press("Home"); await pg.wait_for_timeout(900)
        after = [await panes.nth(i).locator("button.tile").count() for i in range(2)]
        print("   Home pressed after clicking the left pane: steps before", before, "after", after)
        await pg.get_by_role("button", name="Back to one result").click(); await pg.wait_for_timeout(1500)
        print("one result again: boards:", await board(), "| slots:", status())
        # solve further
        sub = pg.locator("p.text-xs.text-muted:visible").first
        print("accuracy line:", " ".join((await sub.inner_text()).split()))
        await pg.get_by_role("button", name="Solve further").click(); await pg.locator("input[aria-label^='Accuracy to reach']").fill("0.35"); await pg.get_by_role("button", name="Go", exact=True).click()
        await pg.wait_for_selector("text=Now within", timeout=600000); await pg.wait_for_timeout(800)
        print("after solve further:", " ".join((await sub.inner_text()).split()))
        await pg.locator(".tabstrip button[aria-label^='Close']").first.click(); await pg.wait_for_timeout(1200)
        print("closed one: tabs strip shown:", await pg.locator(".tabstrip").count(), "| boards:", await board(), "| slots:", status())
        print(errs[:3]); await b.close()
asyncio.run(main())
