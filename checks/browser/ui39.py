import asyncio
from playwright.async_api import async_playwright
# One action shown alone: clicking an action in the chart's colour key fades the hands that never take it, draws only
# that action in the rest, says how much of the range it is, and narrows the "Every hand" table to those hands, most
# often first. Clicking it again, or moving to another decision, shows everything.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1920, "height": 1080}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up").click(); await pg.wait_for_timeout(600)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♠", "7♥", "2♦", "9♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=400000); await pg.wait_for_timeout(1200)
        keys = pg.locator("button.key-btn:visible"); names = [" ".join(t.split()) for t in await keys.all_inner_texts()]; print("colour key:", names)
        faded = lambda: pg.evaluate("() => [...document.querySelectorAll('.res-col [aria-label]')].filter(e => e.offsetParent !== null && e.classList.contains('opacity-20')).length")
        clear = lambda: pg.evaluate("() => [...document.querySelectorAll('.res-col .aspect-square div')].filter(e => e.offsetParent !== null && e.style.background === 'transparent').length")
        print("before: faded squares", await faded(), "| hidden bars", await clear())
        i = next(k for k, n in enumerate(names) if n.lower().startswith("bet"))
        await keys.nth(i).click(); await pg.wait_for_timeout(400)
        note = " ".join((await pg.locator("p[role=status]:visible", has_text="Only").inner_text()).split()); print("note:", note)
        f1, c1 = await faded(), await clear(); print("after: faded squares", f1, "| hidden bars", c1, "| pressed:", await keys.nth(i).get_attribute("aria-pressed"))
        if not f1 or not c1: bad.append("chart did not narrow to the action")
        await pg.screenshot(path="/tmp/shots/solo1.png")
        await pg.locator("[role=tab]:visible", has_text="Every hand").first.click(); await pg.wait_for_timeout(500)
        count = " ".join((await pg.locator("span.text-muted:visible", has_text="hands").first.inner_text()).split())
        col = await pg.evaluate("(i) => [...document.querySelectorAll('table tbody tr')].filter(e => e.offsetParent !== null).slice(0, 8).map(r => r.children[2 + i].innerText)", i)
        sortd = await pg.locator("th[aria-sort=descending]:visible").inner_text()
        print("table:", count, "| sorted by:", " ".join(sortd.split()), "| that column, top rows:", col)
        nums = [int(x.rstrip('%')) for x in col if x]
        if len(nums) != len(col) or nums != sorted(nums, reverse=True): bad.append("table not narrowed and sorted by the action")
        await pg.screenshot(path="/tmp/shots/solo2.png")
        await pg.get_by_role("button", name="Show every action").click(); await pg.wait_for_timeout(300)
        print("cleared: faded squares", await faded(), "| table:", " ".join((await pg.locator("span.text-muted:visible", has_text="hands").first.inner_text()).split()))
        # moving to another decision clears it
        await pg.locator("[role=tab]:visible", has_text="Overview").first.click(); await keys.nth(i).click(); await pg.wait_for_timeout(200)
        await pg.locator("button.action-row:visible").first.click(); await pg.wait_for_timeout(1200)
        print("after moving on: any pressed:", await pg.locator("button.key-btn[aria-pressed=true]:visible").count())
        if await pg.locator("button.key-btn[aria-pressed=true]:visible").count(): bad.append("stayed narrowed on a new decision")
        print("errors:", errs[:3]); 
        if errs: bad.append("page errors")
        print("faults:", bad or "none"); await b.close()
asyncio.run(main())
