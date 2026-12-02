import asyncio
from playwright.async_api import async_playwright
# Solved preflop charts on the heads-up page: a shipped chart opens without solving, says what it is, shows the button's
# first decision, follows a line to the big blind's reply, lists the ways to see a flop, hands one of them to the
# spot builder, and the page still fits the window at three sizes. Under a minute.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        for W, H in ((1920, 1080), (1366, 768), (1080, 720)):
            pg = await (await b.new_context(viewport={"width": W, "height": H})).new_page(); errs = []
            pg.on("pageerror", lambda e: errs.append(str(e)))
            await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1200)
            await pg.get_by_role("button", name="Tools").first.click(); await pg.wait_for_timeout(500)
            await pg.get_by_role("tab", name="Heads-up, limps and raises").click(); await pg.wait_for_timeout(500)
            stacks = await pg.locator("[aria-label='Open a solved chart'] button").all_inner_texts()
            await pg.locator("[aria-label='Open a solved chart'] button").first.click(); await pg.wait_for_timeout(1200)
            over = await pg.evaluate("document.documentElement.scrollHeight - window.innerHeight")
            if W == 1920:
                print("charts offered:", stacks)
                print("banner:", " ".join((await pg.locator("div.bg-felt-light:visible", has_text="Solved chart").first.inner_text()).split())[:330])
                print("situation:", await pg.locator("h2:visible").first.inner_text(), "|", [" ".join(t.split()) for t in await pg.locator(".action-row:visible").all_inner_texts()])
                await pg.locator("button.action-go").nth(0).click(); await pg.wait_for_timeout(400)
                print("after the first action:", await pg.locator("h2:visible").first.inner_text(), "|", [" ".join(t.split())[:40] for t in await pg.locator(".action-row:visible").all_inner_texts()])
                ways = pg.locator("section, div.panel", has_text="Ways to see a flop").last
                print("ways to see a flop:", await pg.get_by_role("button", name="Study on a flop").count(), "lines")
                await pg.screenshot(path="/tmp/shots/chart20.png")
                st = pg.get_by_role("button", name="Study on a flop").first
                if await st.count():
                    await st.click(); await pg.wait_for_timeout(1500)
                    print("handed to the builder:", " ".join((await pg.locator("aside").first.inner_text()).split())[:160])
                else: bad.append("no way to study a flop line")
            print(f"{W}x{H}: page taller than the window by {over}px | errors {errs[:2]}")
            if over > 2 or errs: bad.append(f"layout or error at {W}")
            await pg.close()
        print("faults:", bad or "none"); await b.close()
asyncio.run(main())
