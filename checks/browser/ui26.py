import asyncio, json, urllib.request
from playwright.async_api import async_playwright
# Three-player "Fewer sizes": find the rarely used bets and raises, solve without them in a new tab, find more on the smaller tree.
def call(cmd, args=None):
    r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765/" + cmd, data=json.dumps(args or {}).encode(), method="POST")); return json.loads(r.read())
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(300)
        await pg.get_by_role("button", name="Raise, two callers").click(); await pg.wait_for_timeout(700)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♠", "7♥", "2♦", "9♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2500); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('nav.action-bar')].some(e => e.offsetParent !== null)", timeout=900000); await pg.wait_for_timeout(2500)
        tabs = lambda: pg.locator(".tabstrip .rtab-name").all_inner_texts()
        slot = lambda: call("mw_status")
        print("tabs:", await tabs(), "| slots:", slot())
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(300)
        panel = pg.locator("div.panel:visible", has=pg.get_by_role("heading", name="Make it simpler to play"))
        await panel.locator("input[type=number]").first.fill("10")
        await panel.get_by_role("button", name="Find them").click()
        await panel.locator("text=/could go|Nothing to drop/").first.wait_for(timeout=300000)
        rows = await panel.locator("ul li").all_inner_texts(); print("found at 10%:", len(rows)); [print("   ", " ".join(r.split())) for r in rows[:8]]
        n_before = len(call("mw_node", {"slot": slot()[-1][0], "which": "base", "history": [], "ev": False})["actions"])
        await panel.get_by_role("button", name="Solve without them, in a new tab").click()
        await pg.wait_for_function("() => document.querySelectorAll('.tabstrip .rtab').length === 2", timeout=900000); await pg.wait_for_timeout(2500)
        print("tabs:", [t[:40] for t in await tabs()], "| slots:", slot())
        await pg.locator("[role=tab]:visible", has_text="Simplify").first.click(); await pg.wait_for_timeout(300)
        panel = pg.locator("div.panel:visible", has=pg.get_by_role("heading", name="Make it simpler to play"))
        print("note on the simpler result:", " ".join((await panel.locator("p.fact").first.inner_text()).split()))
        await panel.locator("input[type=number]").first.fill("10"); await panel.get_by_role("button", name="Find them").click()
        await panel.locator("text=/could go|Nothing to drop/").first.wait_for(timeout=300000)
        rows2 = await panel.locator("ul li").all_inner_texts(); print("found on the simpler tree at 10%:", len(rows2)); [print("   ", " ".join(r.split())) for r in rows2[:4]]
        same = set(" ".join(r.split()).rsplit(" used", 1)[0] for r in rows) & set(" ".join(r.split()).rsplit(" used", 1)[0] for r in rows2); print("lines listed in both (should be none):", sorted(same))
        await pg.locator(".tabstrip button[aria-label^='Show']").first.click(); await pg.wait_for_timeout(2500)
        print("side by side panes:", await pg.evaluate("() => [...document.querySelectorAll('.bg-paper.h-full')].filter(e => e.offsetParent !== null).map(e => [e.getBoundingClientRect().width|0, e.scrollHeight <= e.clientHeight + 1])"))
        await pg.screenshot(path="/tmp/z_fewer3.png")
        print(errs[:3]); await b.close()
asyncio.run(main())
