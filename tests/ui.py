"""Run with Playwright and Chromium. Synthetic telemetry stays in the test."""

from pathlib import Path
import base64, json, os, math, time
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
html = (root / "ui/index.html").read_text()
for key, path in [
    ("/*STYLE*/", "ui/style.css"),
    ("/*SCRIPT*/", "ui/app.js"),
    ("<!--BRAND-->", "assets/brand/traffic_limit.svg"),
]:
    html = html.replace(key, (root / path).read_text())
for token, font in [("__FONT__", "Medium"), ("__BOLD__", "ExtraBold")]:
    html = html.replace(
        token,
        base64.b64encode(
            (root / f"assets/fonts/Manrope-{font}.ttf").read_bytes()
        ).decode(),
    )


def wait_event(page, event):
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        if page.evaluate("(event) => window.sent.includes(event)", event):
            return
        page.wait_for_timeout(30)
    raise AssertionError((event, page.evaluate("window.sent")))


with sync_playwright() as pw:
    browser = pw.chromium.launch(executable_path=os.environ.get("CHROMIUM"))
    p = browser.new_page()
    errors = []
    p.on("pageerror", lambda e: errors.append(str(e)))
    p.add_init_script("window.sent=[]; window.ipc={postMessage:s=>sent.push(s)}")
    p.route(
        "https://trafficlimit.localhost/",
        lambda r: r.fulfill(
            status=200, content_type="text/html; charset=utf-8", body=html
        ),
    )
    p.goto("https://trafficlimit.localhost/")
    assert p.evaluate("sent.includes('ready') && !sent.includes('painted')")
    assert p.locator("nav button").count() == 5
    keys = [
        "chrome.exe",
        "Telegram.exe",
        "Steam.exe",
        "Code.exe",
        "OneDrive.exe",
        "Discord.exe",
        "svchost.exe",
        "Закрыто.exe",
    ]
    scales = [1, 3, 7, 12, 24]
    t = int(time.time()) * 1000
    sample = dict(
        version="1.0.2",
        settings=dict(
            traySpeed=True,
            monthlyLimit=300,
            dailyLimit=10,
            downloadLimit=15,
            uploadLimit=5,
            themeMode="dark",
            autoPauseAtLimit=True,
        ),
        speed=[14.8, 2.31],
        history=[
            [
                t - i * 1000,
                [
                    10 + math.sin(i / 18) * 4 + math.cos(i * 13.9) * 2,
                    2 + math.cos(i / 25),
                ],
            ]
            for i in reversed(range(300))
        ],
        summary=[[1.4e9, 232e6], [3e9, 352e6], [17.7e9, 3e9], [21.5e9, 3.3e9]],
        apps=[
            [
                name,
                [[2**20 * (8 - i) * 17 * s, 2**20 * (9 - i) * s] for s in scales],
                [7.3 / (i + 1), 0.26 * (i + 1)] if i < 7 else None,
                [1830 + 5 * i, 24 - i] if i < 7 else None,
            ]
            for i, name in enumerate(keys)
        ],
        session=[865e6, 98e6],
        since="14:37",
        online=True,
        driver=True,
        adapters=["Ethernet"],
        net=True,
        charts=[
            [[int(2e8 * math.sin(i / 5) ** 2), i * 2e6] for i in range(n)]
            for n in [24, 24, 7, 31, 12]
        ],
    )
    # A model delivered while running in the tray must not confirm a frame.
    p.evaluate(
        "Object.defineProperty(document, 'hidden', {value: true, configurable: true})"
    )
    p.evaluate("m=>receive(m)", sample)
    p.evaluate(
        "() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))"
    )
    assert not p.evaluate("sent.includes('painted')")
    p.evaluate("delete document.hidden")
    p.evaluate("m=>receive(m)", sample)
    wait_event(p, "painted")
    assert p.locator("#dashboard").is_visible()
    assert p.locator("#totals").inner_text().strip()
    p.evaluate("document.fonts.ready")
    p.reload()
    wait_event(p, "ready")
    p.evaluate("m=>receive(m)", sample)
    wait_event(p, "painted")
    assert p.locator("#dashboard").is_visible()
    assert p.locator("#totals").inner_text().strip()
    assert p.evaluate("sent") == ["ready", "painted"]
    for w, h in [(1200, 760), (960, 600), (800, 540)]:
        p.set_viewport_size(dict(width=w, height=h))
        for i in range(5):
            p.locator("nav button").nth(i).click()
            assert p.locator("h1").inner_text() in [
                "Обзор",
                "Графики",
                "Приложения",
                "Ограничения",
                "Настройки",
            ]
            if os.getenv("PREVIEW"):
                p.screenshot(path=f"{os.environ['PREVIEW']}/{w}-{i}.png")
            assert p.evaluate(
                'document.body.scrollWidth <= innerWidth && document.querySelector("main").scrollWidth <= document.querySelector("main").clientWidth+1'
            ), (w, i)
    assert "1.0.2" in p.locator("#version").inner_text()
    p.locator("#traySpeed").click()
    assert not json.loads(p.evaluate("sent.at(-1)"))["traySpeed"]
    p.locator("nav button").nth(2).click()
    for i, scale in enumerate(scales):
        p.locator("#filters button").nth(i).click()
        assert p.locator("#rows .row").count() == 8
        assert (
            p.locator("#total")
            .inner_text()
            .endswith(p.evaluate("n=>data(n)", 656 * scale * 2**20))
        )
        if i == 2:
            assert "Мбит/с" not in p.locator("#rows").inner_text()
    p.locator("#head button").last.click()
    assert "Закрыто.exe" in p.locator("#rows .row").first.inner_text()
    p.fill("#search", "cHroMe")
    assert p.locator("#rows .row").count() == 1
    p.fill("#search", "")
    sample["apps"][0][0] = '<svg onload="window.fail=true">'
    sample.update(online=False, driver=False)
    p.evaluate("m=>receive(m)", sample)
    assert p.locator("#rows svg").count() == 0
    assert "НЕТ СВЯЗИ" in p.locator("#status").inner_text().upper()
    p.locator("nav button").nth(1).click()
    p.click("#reset")
    p.click("#cancel")
    assert "reset" not in p.evaluate("sent")
    p.click("#reset")
    p.click("#erase")
    assert p.evaluate("sent.at(-1)") == "reset"
    assert not errors, errors
    browser.close()
    print("UI OK")
