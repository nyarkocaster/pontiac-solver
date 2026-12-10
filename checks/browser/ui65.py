import asyncio, re
from playwright.async_api import async_playwright
# Adjust to a player, range reads: the same spot solved twice, the second time with one player's range cut down to
# strong hands. Adjust on the first result offers the second as the read, says what is different about the range
# in a sentence, and asks about the other player's decisions; the graded answer agrees with the numbers shown.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1200)
        flat = lambda s: " ".join(s.split())
        async def solve():
            await pg.wait_for_timeout(2000); await pg.get_by_role("button", name="Solve this spot").click(); await pg.wait_for_timeout(1500)
            await pg.wait_for_function("() => [...document.querySelectorAll('.res-grid button.action-row')].some(e => e.offsetParent !== null) && !document.querySelector('.lockpins')", timeout=600000); await pg.wait_for_timeout(1500)
        await pg.get_by_role("button", name="Tournament").click(); await pg.get_by_role("button", name="Heads-up", exact=True).click(); await pg.wait_for_timeout(500)
        byhand = pg.get_by_role("button", name="Set the actions and ranges by hand instead")
        if await byhand.count(): await byhand.click()
        await pg.get_by_role("button", name="Clear", exact=True).click()
        for c in ["A♥", "8♠", "3♦", "2♣"]: await pg.get_by_role("button", name=c, exact=True).click()
        await solve()
        A = pg.locator("[data-adjust]:visible")
        await pg.locator("[data-adjust-open]:visible").first.click(); await pg.wait_for_timeout(800)
        t = flat(await A.inner_text()); print("one result:", t[:120])
        if "different range" not in t: bad.append("the third way (a different range) is not explained")
        await pg.keyboard.press("Escape")
        # the second result: one player holds only strong hands
        await pg.locator("nav.metal-bar").get_by_role("button", name="Study a spot", exact=True).click(); await pg.wait_for_timeout(600)
        boxes = pg.locator("textarea[aria-label$=' range']"); n = await boxes.count()
        names = [await boxes.nth(i).get_attribute("aria-label") for i in range(n)]; print("range boxes:", names)
        await boxes.nth(n - 1).fill("AA,KK,QQ,JJ,TT,AKs,AQs,AJs,AKo,AQo,KQs"); await pg.wait_for_timeout(600)
        await solve()
        tabs = pg.locator(".rtab"); print("tabs:", await tabs.count())
        await tabs.first.click(); await pg.wait_for_timeout(1200)
        await pg.locator("[data-adjust-open]:visible").first.click()
        await pg.wait_for_function("() => { const a = [...document.querySelectorAll('[data-adjust]')].find(e => e.offsetParent !== null); return a && !/Looking through/.test(a.innerText); }", timeout=120000); await pg.wait_for_timeout(600)
        if not await A.locator("[data-question]").count(): bad.append("no questions from a range read: " + flat(await A.inner_text())[:300])
        else:
            read = flat(await A.locator("[data-read]").inner_text()); print("read:", read)
            if not await A.locator("[data-rangeread]").count() or "narrower" not in read: bad.append("the read does not say the range is narrower")
            for k in range(5):
                qn = flat(await A.locator("[data-question]").inner_text()); line = flat(await A.locator("[data-line]").inner_text())
                await pg.keyboard.press("1"); await pg.wait_for_timeout(500)
                ans = flat(await A.locator("[data-answer]").inner_text()); nums = flat(await A.locator("[data-numbers]").inner_text())
                if "Button's range" in qn: bad.append("a question about the player being read: " + qn[:80])
                print(f"Q{k+1}:", line[-90:], "|", qn[:110], "|", ans[:150])
                m = re.search(r"(\d+)% of the time here; against the usual range, (\d+)%", ans)
                if not m: bad.append("answer has no numbers: " + ans[:120])
                else:
                    d = int(m.group(1)) - int(m.group(2)); said = "more" if "more often" in ans.lower().split("against this player")[0] else "less" if "less often" in ans.lower().split("against this player")[0] else "same"
                    if (d >= 5 and said != "more") or (d <= -5 and said != "less"): bad.append(f"grade disagrees with numbers: {ans[:140]}")
                if k == 0: await pg.screenshot(path="/tmp/shots/adjust_range.png")
                await pg.keyboard.press("Enter"); await pg.wait_for_timeout(400)
        print("page errors:", errs); print("PROBLEMS:", bad or "none")
        if errs: bad.append("page errors")
        await b.close()
asyncio.run(main())
