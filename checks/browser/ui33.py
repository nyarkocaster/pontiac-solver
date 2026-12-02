import asyncio, sys, time
from playwright.async_api import async_playwright
# The leak finder: open a record of many hands, choose whose hands they are, review the biggest ones and read the report.
# Needs a file of hands in a layout the app reads; pass its path. Each hand is a full solve, so this takes a long time.
FILE = sys.argv[1]; PLAYER = sys.argv[2] if len(sys.argv) > 2 else ""; COUNT = sys.argv[3] if len(sys.argv) > 3 else "5"
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        ctx = await b.new_context(viewport={"width": 1920, "height": 1080}); pg = await ctx.new_page(); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.get_by_role("button", name="Study a spot").first.click(); await pg.wait_for_timeout(400)
        await pg.get_by_role("button", name="Paste a hand history").click(); await pg.wait_for_timeout(300)
        await pg.get_by_label("Open a file").set_input_files(FILE); await pg.wait_for_timeout(2500)
        who = pg.get_by_label("Read it as the hands of")
        if await who.count():
            print("players offered:", (await who.locator("option").all_inner_texts())[:7])
            if PLAYER: await who.select_option(PLAYER); await pg.wait_for_timeout(2000)
            print("reading it as:", await who.input_value())
        box = pg.locator("[aria-label='Leak finder']")
        t = await pg.inner_text("body"); i = t.find("hands in this session"); print("session:", " ".join(t[max(0, i - 6):i + 260].split()))
        await box.locator("#leak-count").fill(COUNT)
        if len(sys.argv) > 4: await box.locator("#leak-size").fill(sys.argv[4])
        t0 = time.time()
        await box.locator("button", has_text="Start").or_(box.locator("button", has_text="Go on")).first.click()
        last = ""
        while True:
            await pg.wait_for_timeout(15000)
            st = box.locator("[role=status]")
            if await st.count() == 0: break
            line = " ".join((await st.inner_text()).split())[:230]
            head = line.split(":")[0]
            if head != last: print(f"   {time.time()-t0:5.0f}s  {line}", flush=True); last = head
        print(f"finished after {time.time()-t0:.0f}s")
        print(" ".join((await box.locator("p.text-sm").first.inner_text()).split()))
        if await box.locator("p[role=status]", has_text="None of the").count():
            for li in await box.locator("details li").all_inner_texts(): print("   hand:", " ".join(li.split()))
            print("errors:", errs[:3]); await b.close(); return
        for tb in await box.locator("table").all():
            for r in await tb.locator("tr").all(): print("   ", " | ".join(" ".join(c.split()) for c in await r.locator("th,td").all_inner_texts()))
            print("   --")
        await box.locator("details summary").click(); await pg.wait_for_timeout(300)
        for li in await box.locator("details li").all_inner_texts(): print("   hand:", " ".join(li.split()))
        await pg.screenshot(path="/tmp/c33.png", full_page=True)
        print("kept for next time:", await pg.evaluate("Object.keys(localStorage).filter(k => k.startsWith('pontiac.leaks')).map(k => k + ' = ' + JSON.parse(localStorage.getItem(k)).length + ' hands')"))
        print("errors:", errs[:3]); await b.close()
asyncio.run(main())
