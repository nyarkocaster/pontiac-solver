# Tools page at four window sizes: how far each column scrolls, chart squares below the window, anything off the right edge. Pass any argument to solve limps-and-raises at every size.
import asyncio, time, sys
from playwright.async_api import async_playwright
SIZES = [(1920,1080),(1536,864),(1366,768),(1280,720)]
JS = """() => {
  const vis = e => e.offsetParent !== null;
  const cols = [...document.querySelectorAll('.tools-side, .tools-main, section.panel.overflow-y-auto')].filter(vis).map(e => [e.className.includes('tools-side') ? 'left' : e.className.includes('tools-main') ? 'right' : 'col', e.scrollHeight - e.clientHeight, e.scrollWidth - e.clientWidth]);
  const off = [...document.querySelectorAll('body *')].filter(e => vis(e) && e.getBoundingClientRect().right > innerWidth + 1).length;
  const clipped = [...document.querySelectorAll('button, h1, h2, h3, label > span, td, th')].filter(e => vis(e) && e.scrollWidth > e.clientWidth + 2 && getComputedStyle(e).overflowX !== 'visible').map(e => e.innerText.slice(0,24)).slice(0,5);
  const charts = [...document.querySelectorAll('.aspect-square')].filter(vis); const last = charts[charts.length-1];
  const below = charts.filter(e => e.getBoundingClientRect().bottom > innerHeight).length;
  return { cols, off, clipped, page: document.documentElement.scrollHeight - innerHeight, squares: charts.length, below };
}"""
async def main():
    full = len(sys.argv) > 1
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        for (w,h) in SIZES:
            ctx = await b.new_context(viewport={"width": w, "height": h}); pg = await ctx.new_page(); errs=[]
            pg.on("pageerror", lambda e: errs.append(str(e)))
            await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1200)
            await pg.get_by_role("button", name="Tools").first.click(); await pg.wait_for_timeout(1500)
            async def rep(name, shot):
                r = await pg.evaluate(JS)
                print(f"{w}x{h} | {name:12} | columns (which, px to scroll down, across) {r['cols']} | squares below the window {r['below']} of {r['squares']} | off right {r['off']} | clipped {r['clipped']} | page {r['page']}")
                await pg.screenshot(path=f"/tmp/tools_{w}_{shot}.png")
            await rep("push or fold", 0)
            await pg.get_by_role("tab", name="Range against range").click(); await pg.wait_for_timeout(2500); await rep("equity", 3)
            await pg.get_by_role("tab", name="3-handed, with prize money").click(); await pg.wait_for_timeout(500); await rep("three, start", "2a")
            await pg.get_by_role("button", name="Find the ranges").click()
            await pg.wait_for_function("() => document.querySelectorAll('.aspect-square').length > 300", timeout=180000); await pg.wait_for_timeout(1500); await rep("three", 2)
            if full or (w,h) in [(1920,1080),(1366,768)]:
                await pg.get_by_role("tab", name="Heads-up, limps and raises").click(); await pg.wait_for_timeout(500); await rep("limps, start", "1a")
                await pg.get_by_role("button", name="Estimate", exact=True).click()
                await pg.wait_for_function("() => document.querySelectorAll('.aspect-square').length > 150", timeout=400000); await pg.wait_for_timeout(2000); await rep("limps", 1)
            print("   errors:", errs[:2], flush=True); await ctx.close()
        await b.close()
asyncio.run(main())
