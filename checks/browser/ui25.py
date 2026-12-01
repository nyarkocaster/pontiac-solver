import asyncio
from playwright.async_api import async_playwright
# Three-player result: a hand followed through the line ("Your hand"), the roll, tracking from a square, the cards on the table.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.setItem('pontiac.table3', 'on')"); await pg.reload(); await pg.wait_for_timeout(1200)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(300)
        await pg.get_by_role("button", name="Raise, two callers").click(); await pg.wait_for_timeout(700)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♠", "7♥", "2♦", "9♣", "4♠"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2500); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('nav.action-bar')].some(e => e.offsetParent !== null)", timeout=600000); await pg.wait_for_timeout(2000)
        panel = pg.locator("div.panel:visible", has=pg.get_by_role("heading", name="Your hand"))
        text = lambda: panel.evaluate("e => [...e.querySelectorAll(':scope > p, :scope > div.mt-3')].map(x => x.innerText.replace(/\\s+/g, ' ').trim()).join(' | ')")
        async def track(h):
            await panel.locator("input").fill(h); await panel.get_by_role("button", name="Track", exact=True).click(); await pg.wait_for_timeout(1500)
        print("before:", await text())
        await track("zz"); print("bad text:", await text())
        await track("KsQd"); print("card on the board:", await text())
        await track("7c2h"); print("hand outside the range:", await text())
        await track("KdQd"); print("KdQd, big blind to act:", await text())
        print("   cards on the table:", await pg.locator("[role=img][aria-label^='Table:']:visible .absolute.bottom-0").locator("[class*=card], .pcard, svg, div").count() > 3)
        await pg.locator("button.action-row:visible").first.click(); await pg.wait_for_timeout(1800)
        print("KdQd at its own decision:", await text())
        mine = await pg.evaluate("() => [...document.querySelectorAll('.ring-mine')].filter(e => e.offsetParent !== null).map(e => e.textContent.trim().slice(0,3))"); print("   square marked on the chart:", mine)
        r1 = await panel.locator("button.chip").inner_text(); await panel.locator("button.chip").click(); await pg.wait_for_timeout(200); print("   roll:", r1, "then", await panel.locator("button.chip").inner_text())
        # the row for the same hand in the full list of the square
        await pg.locator(".ring-mine:visible").first.click(); await pg.wait_for_timeout(500)
        chips = pg.locator("p:visible", has_text="Track a hand:").locator("button.chip"); names = await chips.all_inner_texts(); print("   hands offered from the square:", names)
        await chips.nth(1).click(); await pg.wait_for_timeout(1500); print("tracked from the square:", await panel.locator("input").input_value(), "|", await text())
        # play on: the hand bets, then see it after the others act
        await pg.locator("button.action-row:visible").nth(1).click(); await pg.wait_for_timeout(1800)
        print("after its bet, next player to act:", await text())
        print("   no page scroll (down, across):", await pg.evaluate("() => [...document.querySelectorAll('.bg-paper.h-full')].filter(e => e.offsetParent !== null).map(e => [e.scrollHeight <= e.clientHeight + 1, e.scrollWidth <= e.clientWidth + 1])"))
        await pg.screenshot(path="/tmp/z_hand3.png")
        await pg.locator("button.action-row:visible").first.click(); await pg.wait_for_timeout(1500)
        await pg.locator("button.action-row:visible").first.click(); await pg.wait_for_timeout(1800)
        print("two actions later:", await pg.locator("nav.action-bar:visible").evaluate("e => e.innerText.replace(/\\s+/g, ' ')"), "|", await text())
        await panel.get_by_role("button", name="Stop tracking").click(); await pg.wait_for_timeout(1200); print("stopped:", await text())
        print(errs[:3]); await b.close()
asyncio.run(main())
