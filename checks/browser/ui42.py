import asyncio, re
from playwright.async_api import async_playwright
# The two-window tabs and the smaller controls: two results side by side each have their own strip of tabs, a tab is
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
        strips = lambda: pg.evaluate("() => [...document.querySelectorAll('.tabstrip')].map(s => [...s.querySelectorAll('.rtab-name')].map(e => e.innerText.trim()))")
        boards = lambda: pg.evaluate("() => [...document.querySelectorAll('nav.action-bar')].filter(e => e.offsetParent !== null).map(e => [Math.round(e.getBoundingClientRect().left), [...e.querySelectorAll('.bcard:not(.bcard-empty)')].map(c => c.innerText.replace(/\\s+/g, '')).join(' ')])")
        await solve(["K♠", "7♥", "2♦", "9♣"]); await solve(["Q♠", "8♥", "3♦", "5♣"]); await solve(["J♠", "T♥", "4♦", "2♣"])
        print("one window:", await strips())
        # reorder inside the strip: drag the third tab before the first
        async def drag(src, x, y):
            r = await src.bounding_box(); await pg.mouse.move(r["x"] + r["width"] / 2, r["y"] + r["height"] / 2); await pg.mouse.down()
            await pg.mouse.move(r["x"] + r["width"] / 2 + 20, r["y"] + r["height"] / 2, steps=3); await pg.mouse.move(x, y, steps=8); await pg.wait_for_timeout(150); await pg.mouse.up(); await pg.wait_for_timeout(1200)
        names = pg.locator(".tabstrip .rtab-name")
        first = await names.nth(0).bounding_box()
        await drag(names.nth(2), first["x"] + 5, first["y"] + 10)
        s = await strips(); print("after dragging the third tab to the front:", s)
        if not s or not s[0][0].startswith("J"): bad.append("drag to reorder did not work")
        # drag a tab into the right half of the results: a second window opens
        await drag(pg.locator(".tabstrip .rtab-name").nth(2), 1500, 500)
        s = await strips(); print("after dragging a tab into the right half:", s, "| boards on screen (left edge, cards):", await boards())
        if len(s) != 2 or len(s[1]) != 1: bad.append("drag to the right did not open a second window")
        print("strip labels:", await pg.locator(".strip-name").all_inner_texts(), "| compact board rows:", await pg.evaluate("() => [...document.querySelectorAll('nav.action-bar')].filter(e => e.offsetParent !== null).map(e => e.querySelectorAll('.board > span.flex').length)"))
        await pg.screenshot(path="/tmp/shots/win2.png")
        # drag a tab from the left strip onto the right strip
        right = await pg.locator(".tabstrip").nth(1).bounding_box()
        await drag(pg.locator(".tabstrip").nth(0).locator(".rtab-name").nth(0), right["x"] + right["width"] - 200, right["y"] + 12)
        s = await strips(); print("after dragging a left tab onto the right strip:", s, "| boards:", await boards())
        if len(s) != 2 or len(s[1]) != 2: bad.append("drag between strips did not work")
        # clicking in the left window gives it the keyboard
        await pg.mouse.click(300, 600); await pg.wait_for_timeout(300)
        print("keys after clicking left:", await pg.locator(".strip-key .strip-name").inner_text())
        await pg.get_by_role("button", name="Back to one result").click(); await pg.wait_for_timeout(1200)
        s = await strips(); print("back to one:", s)
        if len(s) != 1 or len(s[0]) != 3: bad.append("back to one result did not bring the tabs together")
        # ---- on one result
        await pg.locator(".info-mark:visible").first.click(); await pg.wait_for_timeout(300)
        note = await pg.locator(".info-note").all_inner_texts(); print("info note:", [n[:70] for n in note])
        if not note: bad.append("info mark shows nothing")
        await pg.keyboard.press("Escape"); await pg.mouse.click(900, 20)
        # an added size, solved in place
        tabs = await pg.locator(".tabstrip .rtab").count()
        d = pg.locator("details:visible", has_text="size for").first; await d.locator("summary").click()
        await pg.locator("input[aria-label^='New bet size']:visible").fill("250")
        await d.get_by_role("button", name="Solve here, replacing this result").click(); await pg.wait_for_timeout(1500)
        await pg.wait_for_function(ready, timeout=400000); await pg.wait_for_timeout(2500)
        acts = await pg.evaluate("() => [...document.querySelectorAll('.res-grid button.action-row')].filter(e => e.offsetParent !== null).map(e => e.innerText.replace(/\\s+/g,' '))")
        print("solved in place:", acts, "| tabs before and after:", tabs, await pg.locator(".tabstrip .rtab").count())
        if not any("250% pot" in a for a in acts) or tabs != await pg.locator(".tabstrip .rtab").count(): bad.append("solve in place failed")
        # a lock on a group of hands
        row = pg.locator("div.row[role=button]:visible", has_text="Top pair").first
        await row.click(); await pg.wait_for_timeout(500)
        await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(300)
        btn = pg.get_by_role("button", name="hands shown").first
        print("lock scope:", " ".join((await btn.inner_text()).split()), "| enabled:", await btn.is_enabled())
        await btn.click(); await pg.wait_for_timeout(300)
        boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']")
        k = await boxes.count(); await boxes.nth(0).fill("0"); await boxes.nth(k - 1).fill("100")
        for i in range(1, k - 1): await boxes.nth(i).fill("0")
        await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(300)
        print("lock listed:", " ".join((await pg.locator("details:visible li", has_text="Top pair").first.inner_text()).split())[:150])
        await pg.locator("button.btn-solve:visible", has_text="Solve").first.click()
        await pg.wait_for_function("() => [...document.querySelectorAll('p')].some(e => e.offsetParent !== null && /The solve on screen uses/.test(e.textContent))", timeout=400000); await pg.wait_for_timeout(1000)
        tp = " ".join((await pg.locator("div.row[role=button]:visible", has_text="Top pair").first.inner_text()).split()); print("top pair after the lock solve:", tp[:90])
        # one play with every hand, priced
        await pg.locator("button", has_text="Normal strategy").first.click() if await pg.locator("button:visible", has_text="Normal strategy").count() else None
        await pg.wait_for_timeout(800)
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(400)
        await pg.locator("button:visible", has_text="Always check").first.click()
        await pg.wait_for_function("() => [...document.querySelectorAll('[role=status]')].some(e => e.offsetParent !== null && /Always check: it costs/.test(e.textContent))", timeout=400000); await pg.wait_for_timeout(800)
        print("one play:", " ".join((await pg.locator("[role=status]:visible", has_text="Always check: it costs").first.inner_text()).split())[:230])
        print("second strategy is called:", await pg.evaluate("() => [...document.querySelectorAll('.seg-on')].filter(e => e.offsetParent !== null).map(e => e.innerText.trim()).filter(t => /Simplified|Vs |locks/.test(t))"))
        body = await pg.inner_text("body"); print("says habit anywhere it should not:", [w for w in ("vs habit", "habit applied", "Against the habit", "against this player") if w in body])
        await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await pg.wait_for_timeout(300)
        # every hand: all and back
        await pg.locator("[role=tab]:visible", has_text="Every hand").first.click(); await pg.wait_for_timeout(400)
        rows = lambda: pg.evaluate("() => [...document.querySelectorAll('table tbody tr')].filter(e => e.offsetParent !== null).length")
        r0 = await rows(); await pg.get_by_role("button", name=re.compile(r"^Show all \d+")).click(); await pg.wait_for_timeout(600); r1 = await rows()
        await pg.get_by_role("button", name="Show only the first 60").click(); await pg.wait_for_timeout(400); r2 = await rows()
        print("every hand rows:", r0, "->", r1, "->", r2)
        if not (r1 > r0 and r2 == r0): bad.append("hand list toggle")
        # colours
        key = lambda: pg.evaluate("() => [...document.querySelectorAll('button.key-btn')].filter(e => e.offsetParent !== null).map(e => getComputedStyle(e.querySelector('span')).backgroundColor)")
        c0 = await key(); await pg.locator("button[aria-pressed]", has=pg.locator("svg")).filter(has_text="olours").first.click() if await pg.locator("button", has_text="Colours").count() else await pg.locator("button[title*='colour-blind']").first.click()
        await pg.wait_for_timeout(500); c1 = await key(); print("action colours:", c0, "->", c1, "| html class cb:", await pg.evaluate("document.documentElement.classList.contains('cb')"))
        if c0 == c1: bad.append("colours did not change")
        await pg.screenshot(path="/tmp/shots/safe.png")
        print("errors:", errs[:3]); 
        if errs: bad.append("page errors")
        print("faults:", bad or "none"); await b.close()
asyncio.run(main())
