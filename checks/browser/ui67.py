import asyncio
from playwright.async_api import async_playwright
# Settings: one panel under the menu bar holds the look, the chart colours (three warm sets and the colour-blind-safe
# one), Pro view and the finished-solve sound (chime, lock opening, silent). Each choice takes effect at once, is
# kept after a reload, and the panel closes on Esc or a click elsewhere. The old menu-bar buttons are gone.
async def main():
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path="/usr/bin/google-chrome", args=["--no-sandbox", "--autoplay-policy=no-user-gesture-required"]); bad = []
        pg = await b.new_page(viewport={"width": 1600, "height": 900}); errs = []
        pg.on("pageerror", lambda e: errs.append(str(e)))
        await pg.goto("http://127.0.0.1:5173/"); await pg.wait_for_timeout(1500)
        await pg.evaluate("localStorage.clear()"); await pg.reload(); await pg.wait_for_timeout(1500)
        S = pg.locator("[data-settings]"); opener = pg.locator("[data-settings-open]")
        old = await pg.locator("nav.metal-bar button", has_text="Chime").count() + await pg.locator("nav.metal-bar button[title$=' look']").count()
        if old: bad.append("old menu-bar buttons are still there")
        await opener.click(); await pg.wait_for_timeout(300)
        if not await S.count(): bad.append("Settings did not open")
        first = await S.locator("[data-colours][aria-checked=true]").get_attribute("data-colours"); print("default colours:", first)
        if first != "moss": bad.append("Moss and clay is not the default")
        # the chips under the hand chart on the setup page take the set's colours? read the palette through a known swatch instead
        await S.locator("[data-look=light]").click(); await pg.wait_for_timeout(200)
        dark = await pg.evaluate("document.documentElement.classList.contains('dark')"); print("light page:", not dark)
        if dark: bad.append("Light page did not apply")
        await pg.screenshot(path="/tmp/shots/settings_light.png")
        await S.locator("[data-look=dark]").click(); await pg.wait_for_timeout(200); await pg.screenshot(path="/tmp/shots/settings_dark.png")
        for c in ("brick", "wine", "safe"):
            await S.locator(f"[data-colours={c}]").click(); await pg.wait_for_timeout(150)
            if await pg.evaluate("localStorage.getItem('pontiac-colours')") != c: bad.append(f"{c} not kept")
        cb = await pg.evaluate("document.documentElement.classList.contains('cb')"); print("colour-blind class with the safe set:", cb)
        if not cb: bad.append("the safe set did not switch the suits")
        await S.locator("[data-colours=wine]").click()
        await S.locator("[data-pro]").click(); await pg.wait_for_timeout(150)
        print("pro:", await pg.evaluate("document.documentElement.classList.contains('pro')"), "| badge:", await opener.inner_text())
        if "PRO" not in await opener.inner_text(): bad.append("no PRO mark on the Settings button")
        for k in ("lock", "off", "chime", "lock"):
            await S.locator(f"[data-sound={k}]").click(); await pg.wait_for_timeout(700)
        print("sound kept as:", await pg.evaluate("localStorage.getItem('pontiac-sound')"))
        await pg.keyboard.press("Escape"); await pg.wait_for_timeout(200)
        if await S.count(): bad.append("Esc did not close Settings")
        await opener.click(); await pg.mouse.click(400, 500); await pg.wait_for_timeout(200)
        if await S.count(): bad.append("a click elsewhere did not close Settings")
        await pg.reload(); await pg.wait_for_timeout(1500); await opener.click(); await pg.wait_for_timeout(300)
        kept = [await S.locator("[data-colours][aria-checked=true]").get_attribute("data-colours"), await S.locator("[data-sound][aria-pressed=true]").get_attribute("data-sound"), await S.locator("[data-pro]").get_attribute("aria-checked"), await S.locator("[data-look][aria-pressed=true]").get_attribute("data-look")]
        print("after a reload:", kept)
        if kept != ["wine", "lock", "true", "dark"]: bad.append(f"choices not kept after a reload: {kept}")
        print("page errors:", errs); print("PROBLEMS:", bad or "none")
        await b.close()
asyncio.run(main())
