import asyncio
from playwright.async_api import async_playwright
# One more size at a decision: on a solved result, a bet size that was not in the tree (a big overbet) is added at one
# decision and the spot is solved again in a new tab, which opens at the same decision with the new size among its
# actions. Also down a line (after a check) and for a raise; sizes that cannot be are refused with a reason.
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
        ready = "() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)"
        await pg.wait_for_function(ready, timeout=400000); await pg.wait_for_timeout(1200)
        acts = lambda: pg.evaluate("() => [...document.querySelectorAll('button.action-row')].filter(e => e.offsetParent !== null).map(e => e.innerText.replace(/\\s+/g,' '))")
        now = lambda: pg.evaluate("() => { const e = [...document.querySelectorAll('.text-xs')].filter(x => x.offsetParent !== null && x.textContent.trim() === 'Now')[0]; return e ? e.parentElement.innerText.replace(/\\s+/g, ' ') : '' }")
        tabs = lambda: pg.locator(".tabstrip .rtab").count()
        async def add(label, value, expect):
            n = await tabs() or 1
            d = pg.locator("details:visible", has_text="size for").first
            if not await d.get_attribute("open"): await d.locator("summary").click()
            await pg.locator(f"input[aria-label^='{label}']:visible").fill(str(value)); await pg.wait_for_timeout(200)
            print("   ", " ".join((await d.locator("span.pb-2").inner_text()).split()))
            await d.get_by_role("button", name="Solve with this size, in a new tab").click()
            await pg.wait_for_function(f"() => document.querySelectorAll('.tabstrip .rtab').length === {n + 1}", timeout=400000)
            await pg.wait_for_function(ready, timeout=400000); await pg.wait_for_timeout(2500)
            a = await acts(); print("    new tab:", (await pg.locator(".tabstrip .rtab-name").all_inner_texts())[-1][:60], "| at:", await now(), "| actions:", a)
            if not any(expect in x for x in a): bad.append(f"new size missing: {expect}")
            return a
        print("first decision:", await acts(), "| at:", await now())
        print("1. a 200% pot overbet at the first decision"); await add("New bet size", 200, "200% pot")
        # down a line: after a check, the other player gets a 300% bet
        print("2. after a check, the next player's 300% bet")
        await pg.locator("button.action-row:visible", has_text="Check").first.click(); await pg.wait_for_timeout(1200)
        print("    at:", await now(), "|", await acts()); a = await add("New bet size", 300, "300% pot")
        # a raise: face the first bet in this tab, add a raise to 5x
        print("3. facing a bet, a raise to 5 times the bet")
        await pg.locator("button.action-row:visible", has_text="Bet").first.click(); await pg.wait_for_timeout(1200)
        print("    at:", await now(), "|", await acts())
        d = pg.locator("details:visible", has_text="size for").first
        if await d.count():
            await d.locator("summary").click(); await pg.locator("input[aria-label^='New raise size']:visible").fill("1.2"); await pg.wait_for_timeout(200)
            print("    too small:", " ".join((await d.locator("p.text-danger").first.inner_text()).split()))
            await pg.locator("input[aria-label^='New raise size']:visible").fill("400"); await pg.wait_for_timeout(200)
            print("    too big:", " ".join((await d.locator("p.text-danger").first.inner_text()).split())[:110])
            await d.locator("summary").click(); await add("New raise size", 5, "Raise")
        print("errors:", errs[:3])
        if errs: bad.append("page errors")
        print("faults:", bad or "none"); await pg.screenshot(path="/tmp/shots/size.png"); await b.close()
asyncio.run(main())
