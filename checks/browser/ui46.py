import asyncio, re
from playwright.async_api import async_playwright
# Two players: several lock sets on one result, each solved once and switched between without solving again.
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
        import time
        acts = lambda: pg.evaluate("""() => [...document.querySelectorAll('button.action-row')].filter(e => e.offsetParent !== null).map(e => e.innerText.split(String.fromCharCode(10)).slice(1).join(' '))""")
        chips = lambda: pg.evaluate("""() => [...document.querySelectorAll('.set-chip')].filter(e => e.offsetParent !== null).map(e => (e.getAttribute('aria-pressed') === 'true' ? '[' : '') + e.innerText.trim().split(String.fromCharCode(10))[0] + (e.getAttribute('aria-pressed') === 'true' ? ']' : ''))""")
        async def lock(first_pct):
            if not await pg.get_by_role("button", name="Add this lock").is_visible(): await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(900)
            boxes = pg.locator("details:visible input[type=number][aria-label$=' percent']"); k = await boxes.count()
            for q in range(k): await boxes.nth(q).fill(str(first_pct) if q == 0 else (str(100 - first_pct) if q == 1 else "0"))
            await pg.get_by_role("button", name="Add this lock").click(); await pg.wait_for_timeout(500)
        async def solve_set():
            await pg.locator("button.btn-solve:visible", has_text="Solve again").click()
            await pg.wait_for_function("() => ![...document.querySelectorAll('button.btn-solve')].some(e => e.offsetParent !== null && /Solving again/.test(e.innerText))", timeout=400000); await pg.wait_for_timeout(1200)
        print("normal:", await acts())
        await lock(100); print("after the first lock, bar:", await chips())
        await solve_set(); print("set 1 solved:", await chips(), await acts())
        await pg.locator("button.set-add:visible").click(); await pg.wait_for_timeout(1200)
        print("new set:", await chips())
        await lock(0); await solve_set(); print("set 2 solved:", await chips(), await acts())
        # a simplification makes a third set
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(400)
        await pg.locator("button:visible", has_text="Always ").nth(1).click()
        await pg.wait_for_function("() => [...document.querySelectorAll('[role=status]')].some(e => e.offsetParent !== null && /: it costs/.test(e.textContent))", timeout=400000); await pg.wait_for_timeout(1200)
        print("set 3 solved:", await chips())
        await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await pg.wait_for_timeout(400)
        # switching: each set's own answer comes back without solving
        for name in ("Lock set", "Lock set 2", "Always", "Lock set"):
            t0 = time.time(); await pg.locator(".set-chip:visible", has_text=name).first.click()
            await pg.wait_for_function("() => ![...document.querySelectorAll('.set-chip')].some(e => e.disabled)", timeout=60000); await pg.wait_for_timeout(700)
            print(f"picked {name!r} in {time.time()-t0:.1f}s:", await chips(), await acts())
        await pg.locator("button.set-chip:visible", has_text="Normal strategy").click(); await pg.wait_for_timeout(700)
        print("normal again:", await chips(), await acts())
        # the list: rename, duplicate, delete
        if not await pg.get_by_role("button", name="Add this lock").is_visible(): await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(300)
        rows = lambda: pg.evaluate("""() => [...document.querySelectorAll('li')].filter(e => e.offsetParent !== null && e.querySelector('button') && /Rename/.test(e.innerText)).map(e => e.innerText.replace(/[ \\n]+/g, ' ').slice(0, 150))""")
        for r in await rows(): print("  row:", r)
        await pg.get_by_role("button", name="Rename").first.click(); await pg.wait_for_timeout(200)
        await pg.keyboard.type("Never bets"); await pg.keyboard.press("Enter"); await pg.wait_for_timeout(300)
        await pg.get_by_role("button", name="Duplicate").first.click(); await pg.wait_for_timeout(1200)
        print("after rename and duplicate:", await chips())
        await pg.screenshot(path="/tmp/ui46_sets.png")
        await pg.get_by_role("button", name="Delete").last.click(); await pg.wait_for_timeout(1000)
        print("after deleting the copy:", await chips())
        await pg.locator(".set-chip:visible", has_text="Lock set 2").first.click(); await pg.wait_for_timeout(1500)
        print("set 2 still there:", await chips(), await acts())
        # every control in the set row and the lock panel has a name a screen reader can say, and the keyboard reaches them
        if not await pg.get_by_role("button", name="Add this lock").is_visible(): await pg.locator("details:visible > summary", has_text="node lock").click(); await pg.wait_for_timeout(600)
        print("controls without a name:", await pg.evaluate("""() => {
          const named = (e) => (e.getAttribute('aria-label') || e.innerText || e.getAttribute('title') || (e.labels && e.labels.length ? e.labels[0].innerText : '') || '').trim().length > 0;
          const box = [...document.querySelectorAll('details')].find(d => d.open && d.offsetParent !== null && /node lock/.test(d.querySelector('summary').innerText));
          const all = [...document.querySelectorAll('.set-chip'), ...(box ? box.querySelectorAll('button, input, select, summary') : [])].filter(e => e.offsetParent !== null);
          return { checked: all.length, unnamed: all.filter(e => !named(e)).map(e => e.outerHTML.slice(0, 90)) };
        }"""))
        await pg.locator("button.set-chip:visible").first.focus(); seen = []
        for _ in range(6):
            seen.append(await pg.evaluate("() => (document.activeElement.innerText || document.activeElement.getAttribute('aria-label') || document.activeElement.tagName).trim().split(String.fromCharCode(10))[0].slice(0, 24)")); await pg.keyboard.press("Tab")
        print("Tab moves through:", seen)
        await pg.locator("button.set-chip:visible", has_text="Lock set 2").focus(); await pg.keyboard.press("Enter"); await pg.wait_for_timeout(1500)
        print("Enter on a set shows it:", await chips())
        print("page errors:", errs)
        await b.close()
asyncio.run(main())
