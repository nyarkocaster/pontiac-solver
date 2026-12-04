import asyncio, re
from playwright.async_api import async_playwright
# Two players: squares picked by hand on the chart become a group a node lock can cover.
# (setup as in ui42) The two-window tabs and the smaller controls: two results side by side each have their own strip of tabs, a tab is
# dragged to reorder it and onto the other strip to move it, the line bar is compact in a narrow window; an info mark
# opens its note; a node lock can cover the group of hands picked by type; an added bet size can be solved in place;
# the hand list shows all and shrinks again; the colour-blind-safe colours switch on and off.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1920, "height": 1080}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        ready = "() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)"
        async def solve(cards):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
            await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
            byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
            if await byhand.count(): await byhand.click()
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            n = await pg.locator(".tabstrip .rtab").count()
            await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n || (n === 0 && [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null))", arg=n, timeout=400000); await pg.wait_for_timeout(1500)
        await solve(["K♥", "9♠", "6♦", "4♣"])
        await pg.locator("button:visible", has_text="Pick squares").first.click(); await pg.wait_for_timeout(300)
        cells = pg.locator("[data-cell]:visible")
        on = await pg.evaluate("() => [...document.querySelectorAll('[data-cell]')].filter(e => e.offsetParent !== null && !e.querySelector('.opacity-60')).slice(0, 40).map(e => +e.dataset.cell)")
        a, z = on[0], on[1]
        b0 = await cells.nth(a).bounding_box(); b1 = await cells.nth(z).bounding_box()
        await pg.mouse.move(b0["x"]+b0["width"]/2, b0["y"]+b0["height"]/2); await pg.mouse.down()
        await pg.mouse.move(b1["x"]+b1["width"]/2, b1["y"]+b1["height"]/2, steps=6); await pg.mouse.up(); await pg.wait_for_timeout(300)
        await cells.nth(on[5]).click(); await pg.wait_for_timeout(300)
        chip = pg.locator("button:visible", has_text="Picking squares").first; print("chip:", " ".join((await chip.inner_text()).split()))
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(300)
        btn = pg.get_by_role("button", name="hands shown").first
        print("lock scope:", " ".join((await btn.inner_text()).split()), "| enabled:", await btn.is_enabled())
        await btn.click(); await pg.wait_for_timeout(300)
        boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
        for q in range(k): await boxes.nth(q).fill("100" if q == 0 else "0")
        await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(600)
        t = await pg.inner_text("body"); print("lock list:", [l for l in t.split("\n") if "picked" in l.lower() or " hands:" in l][:4])
        await pg.screenshot(path="/tmp/ui44_pick.png")
        # a picked square is taken out again by starting a stroke on it; the brush off, a click selects a hand as before
        await cells.nth(on[5]).click(); await pg.wait_for_timeout(200)
        print("chip after taking one out:", " ".join((await chip.inner_text()).split()))
        await chip.click(); await pg.wait_for_timeout(200)
        await cells.nth(on[5]).click(); await pg.wait_for_timeout(500)
        print("brush off, a click opens the hand:", await pg.locator("[aria-label='The hand picked in the chart']:visible").count() > 0 or "Suit by suit" in await pg.inner_text("body"))
        print("page errors:", errs)
        await b.close()
asyncio.run(main())
