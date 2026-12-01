import asyncio, json, urllib.request
from playwright.async_api import async_playwright
def call(cmd):
    r = urllib.request.urlopen(urllib.request.Request("http://127.0.0.1:8765/" + cmd, data=b"{}", method="POST")); return json.loads(r.read())
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"])
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs=[]
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        n0 = len(call("library_entries"))
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up").click(); await pg.wait_for_timeout(600)
        for cards in (["K♠", "7♥", "2♦", "9♣"], ["Q♠", "J♥", "4♦", "4♣"], ["A♠", "A♥"]):
            await pg.get_by_role("button", name="Clear", exact=True).click()
            for c in cards: await pg.get_by_role("button", name=c, exact=True).click()
            await pg.wait_for_timeout(1800)
            q = pg.get_by_role("button", name="Queue", exact=True)
            print("cards", len(cards), "-> Queue button enabled:", not await q.is_disabled())
            if not await q.is_disabled(): await q.click(); await pg.wait_for_timeout(300)
        print("queued:", await pg.locator("section.panel ol li").count())
        await pg.get_by_role("button", name="Solve the 2 waiting").click()
        await pg.wait_for_function("() => document.querySelectorAll('section.panel ol li').length === 2 && [...document.querySelectorAll('section.panel ol li')].every(l => /Saved|Failed|Skipped/.test(l.textContent))", timeout=500000)
        await pg.wait_for_timeout(1500)
        print("queue rows:", [" ".join(t.split())[:110] for t in await pg.locator("section.panel ol li").all_inner_texts()])
        print("library entries added:", len(call("library_entries")) - n0, "| names:", [e["name"][-22:] for e in call("library_entries")][-2:])
        print("page is back on the setup it had (two aces on the board):", await pg.locator(".deck-on").count(), "| still on Study a spot:", await pg.locator("h1", has_text="Study a spot").is_visible())
        print("result tabs opened by the queue:", await pg.evaluate("() => document.querySelectorAll('.tabstrip .rtab').length"), "| slots:", call("slots_status"))
        print(errs[:3]); await b.close()
asyncio.run(main())
