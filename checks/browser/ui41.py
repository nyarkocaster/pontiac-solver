import asyncio, re
from playwright.async_api import async_playwright
# Minimum bet: in a limped heads-up pot (2.25 bb) a "33% of the pot" bet would be 0.7 bb, below the one big blind the
# rules allow. The first decision must offer 1.0 bb instead, and a raised pot's sizes must be unchanged.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        async def solve(limp):
            await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1200)
            await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
            await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click()
            await pg.get_by_role("button", name="20 bb", exact=True).first.click(); await pg.wait_for_timeout(600)
            await pg.get_by_role("button", name="Switch the table to 0.125 bb ante each").click(); await pg.wait_for_timeout(1500)
            sec = pg.locator("section.panel", has=pg.locator("h2.step-title", has_text="Before the flop"))
            if limp:
                await sec.locator("button.action-go:visible", has_text="Limp").click(); await pg.wait_for_timeout(400)
                await sec.locator("button.action-go:visible", has_text="Check").click(); await pg.wait_for_timeout(1500)
            else:
                await sec.locator("button.action-go:visible", has_text="Raise to 2").click(); await pg.wait_for_timeout(400)
                await sec.locator("button.action-go:visible", has_text="Call").click(); await pg.wait_for_timeout(1500)
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in ["K♠", "7♥", "2♦", "9♣"]: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.locator("label.field", has_text="Turn bets").locator("input").fill("33%, 75%"); await pg.wait_for_timeout(2000)
            await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null)", timeout=400000); await pg.wait_for_timeout(1200)
            acts = await pg.evaluate("() => [...document.querySelectorAll('.res-grid button.action-row')].filter(e => e.offsetParent !== null).map(e => e.innerText.replace(/\\s+/g,' '))")
            pot = " ".join((await pg.locator(".tile-now:visible").first.inner_text()).split())
            return acts, pot
        acts, pot = await solve(True); print("limped pot:", pot, "|", acts)
        bets = [float(m.group(1)) for a in acts for m in [re.search(r"Bet ([\d.]+)bb", a)] if m]
        if not bets or min(bets) < 0.999: bad.append(f"a bet below one big blind is offered: {bets}")
        acts, pot = await solve(False); print("raised pot:", pot, "|", acts)
        bets = [float(m.group(1)) for a in acts for m in [re.search(r"Bet ([\d.]+)bb", a)] if m]
        if not bets or min(bets) < 0.999: bad.append(f"raised pot: {bets}")
        print("errors:", errs[:3]); 
        if errs: bad.append("page errors")
        print("faults:", bad or "none"); await b.close()
asyncio.run(main())
