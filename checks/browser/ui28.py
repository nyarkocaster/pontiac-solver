import asyncio, json, time, urllib.request
from playwright.async_api import async_playwright
# Three-player result in the two-player layout, the less common paths: a habit, tournament amounts, a flop start with
# its card picker, a hidden tab put aside and brought back, a simpler result saved and reopened, light colours and Pro
# mode; and the short-window switch on Range against range. The flop solve takes about 18 minutes on two cores.
# Pass "late" to skip the habit and tournament checks and go straight to the flop.
def call(cmd, args=None):
    r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765/" + cmd, data=json.dumps(args or {}).encode(), method="POST")); return json.loads(r.read())
FIT = """() => { const vis = e => e.offsetParent !== null; const pane = [...document.querySelectorAll('.bg-paper.h-full')].filter(vis);
  const g = [...document.querySelectorAll('.res-col')].filter(vis)[0]?.querySelector('.grid'); const r = g ? g.getBoundingClientRect() : null;
  return { noPageScroll: pane.map(e => e.scrollHeight <= e.clientHeight + 1 && e.scrollWidth <= e.clientWidth + 1), chartBottom: r ? Math.round(r.bottom) : null, window: innerHeight, offRight: [...document.querySelectorAll('body *')].filter(e => vis(e) && e.getBoundingClientRect().right > innerWidth + 1).length }; }"""
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        crumbs = lambda: pg.locator("nav.action-bar:visible").evaluate("e => e.innerText.replace(/\\s+/g, ' ')")
        async def setup(cards, tourney=False, habit=False):
            await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
            await pg.get_by_role("button", name="Tournament" if tourney else "Cash game").click(); await pg.wait_for_timeout(300)
            await pg.get_by_role("button", name="Raise, two callers").click(); await pg.wait_for_timeout(800)
            if habit:
                await pg.get_by_label("BTN player type").select_option(label="Calling station"); await pg.wait_for_timeout(500)
                sel = pg.locator("label.field", has_text="Exploit a habit").locator("select"); opts = await sel.locator("option").all_inner_texts()
                await sel.select_option(index=[i for i,o in enumerate(opts) if "station" in o.lower()][0])
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(2500)
        async def solve(timeout=600000):
            n = await pg.locator(".tabstrip .rtab").count(); t = time.time()
            await pg.get_by_role("button", name="Solve this spot").click()
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n || (n === 0 && [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null))", arg=n, timeout=timeout); await pg.wait_for_timeout(3000)
            return time.time() - t
        import sys
        if "late" in sys.argv:
            await setup(["K♠", "7♥", "2♦", "9♣", "4♠"]); await solve(); await setup(["K♠", "7♥", "2♦", "9♣", "4♠"], tourney=True); await solve()
        else:
            # 1. a habit: the strategy switch, the other strategy beside each action, the line's frequency, the square dropped
            await setup(["K♠", "7♥", "2♦", "9♣", "4♠"], habit=True); await solve()
            print("1. habit. switch:", await pg.locator("div.seg[aria-label='Which strategy to show']:visible button").all_inner_texts())
            print("   first action row:", " ".join((await pg.locator("button.action-row:visible").first.inner_text()).split()))
            await pg.locator(".res-col:visible .grid > *").nth(14).click(); await pg.wait_for_timeout(500)
            print("   square clicked, its panel shows:", await pg.locator(".res-col:visible h3", has_text="KK").count() == 1)
            await pg.keyboard.press("1"); await pg.wait_for_timeout(1500)
            print("   after the first action, square panel gone:", await pg.locator(".res-col:visible h3", has_text="KK").count() == 0)
            await pg.keyboard.press("2"); await pg.wait_for_timeout(1500)
            print("   line text:", " ".join((await pg.locator(".res-col:visible h2 + p, .res-col:visible div:has(> h2) + p").first.inner_text()).split()))
            print("   fit:", await pg.evaluate(FIT)); await pg.screenshot(path="/tmp/c28_habit.png")
            # 2. tournament amounts
            await setup(["K♠", "7♥", "2♦", "9♣", "4♠"], tourney=True); await solve()
            print("2. tournament. title:", await pg.locator("h1:visible").first.inner_text())
            print("   table:", await pg.locator("[role=img][aria-label^='Table:']:visible").get_attribute("aria-label"))
            print("   rows:", [" ".join(x.split()) for x in await pg.locator("button.action-row:visible").all_inner_texts()])
            await pg.screenshot(path="/tmp/c28_tourney.png")
        # 3. a flop start: the chart, then the card picker in the left column
        await setup(["K♠", "7♥", "2♦"]); secs = await solve(2400000)
        print(f"3. flop start, solved in {secs:.0f}s. slots (id, bytes, put aside):", call("mw_status"))
        print("   fit:", await pg.evaluate(FIT))
        for _ in range(3): await pg.keyboard.press("1"); await pg.wait_for_timeout(2500)
        print("   after three checks:", await crumbs())
        print("   card picker in the left column:", await pg.locator(".res-col:visible").first.locator("h2", has_text="Deal the turn").count() == 1, "| cards offered:", await pg.locator(".res-col:visible").first.locator("button.deck-btn:not([disabled])").count())
        await pg.screenshot(path="/tmp/c28_flop_deal.png")
        await pg.locator(".res-col:visible").first.locator("button.deck-btn:not([disabled])").first.click(); await pg.wait_for_timeout(4000)
        print("   after a turn card:", await crumbs()); print("   fit:", await pg.evaluate(FIT))
        # 4. the flop result hidden, put aside, and brought back
        before = call("mw_status")
        await pg.locator(".tabstrip .rtab").first.click(); await pg.wait_for_timeout(4000)
        aside = call("mw_status"); print("4. another tab shown. slots:", aside)
        await pg.locator(".tabstrip .rtab").nth(2).click(); await pg.wait_for_timeout(6000)
        print("   flop tab shown again:", await crumbs(), "| slots:", call("mw_status"))
        # 5. a simpler result, saved to the library and opened again
        await pg.locator(".tabstrip .rtab").first.click(); await pg.wait_for_timeout(2500)
        await pg.keyboard.press("Home"); await pg.wait_for_timeout(1200)
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(300)
        panel = pg.locator("div.panel:visible", has=pg.get_by_role("heading", name="Make it simpler to play"))
        await panel.locator("input[type=number]").first.fill("10"); await panel.get_by_role("button", name="Find them").click()
        await panel.locator("text=/could go|Nothing to drop/").first.wait_for(timeout=120000)
        n = await panel.locator("ul li").count(); print("5. river spot, bets under 10%:", n)
        if n:
            tabs = await pg.locator(".tabstrip .rtab").count()
            await panel.get_by_role("button", name="Solve without them, in a new tab").click()
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n", arg=tabs, timeout=300000); await pg.wait_for_timeout(3000)
            await pg.get_by_role("button", name="Save to library").click(); await pg.wait_for_timeout(3000)
            ents = call("library_entries"); print("   library entries:", len(ents), "| saved button:", await pg.locator("button:visible", has_text="Saved to library").count() == 1)
            tabs = await pg.locator(".tabstrip .rtab").count()
            await pg.get_by_role("button", name="Library").first.click(); await pg.wait_for_timeout(1200)
            await pg.get_by_role("button", name="Open", exact=True).first.click()
            await pg.wait_for_function("(n) => document.querySelectorAll('.tabstrip .rtab').length > n", arg=tabs, timeout=120000); await pg.wait_for_timeout(3000)
            await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(300)
            panel = pg.locator("div.panel:visible", has=pg.get_by_role("heading", name="Make it simpler to play"))
            print("   reopened, note:", " ".join((await panel.locator("p.fact").first.inner_text()).split())[:90])
            print("   reopened, actions at the start:", [" ".join(x.split()) for x in await pg.locator("button.action-row:visible").all_inner_texts()])
        # 6. light colours and Pro mode
        await pg.get_by_role("button", name="Light").click(); await pg.wait_for_timeout(600); await pg.screenshot(path="/tmp/c28_light.png")
        await pg.get_by_role("button", name="Pro").click(); await pg.wait_for_timeout(600); await pg.screenshot(path="/tmp/c28_light_pro.png")
        print("6. light and Pro. fit:", await pg.evaluate(FIT))
        await pg.get_by_role("button", name="Tools").first.click(); await pg.wait_for_timeout(1500); await pg.screenshot(path="/tmp/c28_tools_light_pro.png")
        await pg.get_by_role("button", name="Pro").click(); await pg.get_by_role("button", name="Dark").click()
        print("   errors so far:", errs[:3]); await ctx.close()
        # 7. Range against range on a short window: one of the two views at a time
        ctx = await b.new_context(viewport={"width": 1366, "height": 768}); pg = await ctx.new_page(); pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1200)
        await pg.get_by_role("button", name="Tools").first.click(); await pg.wait_for_timeout(800)
        await pg.get_by_role("tab", name="Range against range").click(); await pg.wait_for_timeout(2500)
        over = lambda: pg.evaluate("() => [...document.querySelectorAll('section.panel.overflow-y-auto')].filter(e => e.offsetParent !== null).map(e => e.scrollHeight - e.clientHeight)")
        print("7. equity at 1366x768, by kind: px to scroll in each column", await over())
        await pg.get_by_role("button", name="Hand by hand").first.click(); await pg.wait_for_timeout(500)
        vis = await pg.evaluate("() => { const s = [...document.querySelectorAll('section.panel .aspect-square')].filter(e => e.offsetParent !== null); return [s.length, s.filter(e => e.getBoundingClientRect().bottom > innerHeight).length]; }")
        print("   hand by hand: px to scroll", await over(), "| squares shown, below the window:", vis)
        await pg.screenshot(path="/tmp/c28_equity.png")
        print("errors:", errs[:3]); await b.close()
asyncio.run(main())
