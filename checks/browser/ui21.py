import asyncio, base64
from playwright.async_api import async_playwright
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1600, "height": 900}, permissions=["clipboard-read", "clipboard-write"], accept_downloads=True)
        pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up").click(); await pg.wait_for_timeout(600)
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["K♠", "7♥", "2♦", "9♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click()
        await pg.wait_for_function("() => [...document.querySelectorAll('button.action-row')].some(e => e.offsetParent !== null)", timeout=300000); await pg.wait_for_timeout(1200)
        async with pg.expect_download() as d:
            await pg.locator("button.chip:visible", has_text="save").click()
        dl = await d.value; await dl.save_as("/tmp/chart.png"); print("saved file:", dl.suggested_filename)
        await pg.locator("button.chip:visible", has_text="copy").last.click(); await pg.wait_for_timeout(600)
        print("copy note:", await pg.locator("span[role=status].text-accent:visible").first.inner_text())
        kinds = await pg.evaluate("async () => (await navigator.clipboard.read()).flatMap(i => i.types)"); print("clipboard holds:", kinds)
        print(errs[:3]); await b.close()
asyncio.run(main())
