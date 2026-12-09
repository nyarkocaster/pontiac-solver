import asyncio, re
from playwright.async_api import async_playwright
# Knockout bounties. Tools, three-handed with prize money: with a bounty on every player the callers call wider and the
# result says bounty money is counted. Study a spot with prize money: the bounty fields appear, a wrong count is refused
# in words, and a right one is accepted.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        await pg.get_by_role("button", name="Tools").first.click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("tab", name="3-handed, with prize money").click(); await pg.wait_for_timeout(500)
        async def run():
            await pg.get_by_role("button", name="Find the ranges").click()
            await pg.wait_for_function("() => [...document.querySelectorAll('button')].some(e => e.innerText.trim() === 'Find the ranges' && !e.disabled) && document.querySelector('.tools-main')?.innerText.includes('%')", timeout=300000); await pg.wait_for_timeout(800)
            t = flat(await pg.locator("body").inner_text())
            return t, [float(x) for x in re.findall(r"(\d+(?:\.\d+)?)%", t)[:6]]
        t0, p0 = await run(); print("no bounties, first percentages:", p0)
        await pg.locator("select[aria-label='Kind of bounty']:visible").select_option("ko"); await pg.wait_for_timeout(300)
        box = pg.get_by_label("Bounty on the button, the small blind and the big blind, in the units of the prizes")
        await box.fill("8, 8"); await pg.wait_for_timeout(300)
        print("two bounties:", flat(await pg.locator("[role=alert]:visible").first.inner_text()) if await pg.locator("[role=alert]:visible").count() else "no message")
        if not await pg.locator("[role=alert]:visible").count(): bad.append("two bounties accepted")
        await box.fill("8, 8, 8"); await pg.wait_for_timeout(300)
        t1, p1 = await run(); print("bounty 8 on each, first percentages:", p1)
        print("says bounty money is counted:", "bounty money" in t1)
        if "bounty money" not in t1 or "bounty money" in t0: bad.append("bounty note")
        if p1 == p0: bad.append("bounties changed nothing")
        await pg.screenshot(path="/tmp/shots/bounty_tools.png")
        await pg.locator("select[aria-label='Kind of bounty']:visible").select_option("pko"); await pg.wait_for_timeout(300)
        print("progressive setting shown:", await pg.locator("input[aria-label^='Percent of the half']:visible").count() == 1)
        if not await pg.locator("input[aria-label^='Percent of the half']:visible").count(): bad.append("no progressive setting")
        # Study a spot, heads-up tournament with prize money
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="3-handed").click(); await pg.wait_for_timeout(600)
        tick = pg.locator("label:visible", has_text="Play for prize money, not chips").locator("input")
        if not await tick.count():
            for s in await pg.locator("details > summary:visible").all():
                if "prize" in (await s.inner_text()).lower() or "More" in await s.inner_text(): await s.click(); await pg.wait_for_timeout(200)
        print("prize-money switch found:", await tick.count())
        if await tick.count():
            await tick.first.check(); await pg.wait_for_timeout(400)
            kind = pg.locator("select[aria-label='Kind of bounty']:visible")
            print("bounty kinds in Study a spot:", [flat(x) for x in await kind.locator("option").all_inner_texts()] if await kind.count() else "missing")
            if await kind.count():
                await kind.select_option("pko"); await pg.wait_for_timeout(300)
                lab = flat(await pg.locator("label.field", has_text="Bounty on").first.inner_text()); print("field:", lab)
                f = pg.get_by_label("The bounty on each player in the hand, in the order named, in the units of the prizes")
                await f.fill("5"); await pg.wait_for_timeout(300)
                msgs = [flat(x) for x in await pg.locator("p.text-danger:visible").all_inner_texts()]; print("one bounty:", msgs[:2])
                if not any("bounties" in m for m in msgs): bad.append("wrong count not refused")
                n = len(lab.split("Bounty on")[1].split(","))
                await f.fill(", ".join(["5"] * n)); await pg.wait_for_timeout(300)
                msgs = [flat(x) for x in await pg.locator("p.text-danger:visible").all_inner_texts()]; print(f"{n} bounties:", msgs[:2])
                if any("bounties" in m for m in msgs): bad.append("right count refused")
                await pg.screenshot(path="/tmp/shots/bounty_spot.png")
            else: bad.append("no bounty fields in Study a spot")
        else: bad.append("prize-money switch not found")
        print("page errors:", errs); print("PROBLEMS:", bad + errs if bad or errs else "none")
        await b.close()
asyncio.run(main())
