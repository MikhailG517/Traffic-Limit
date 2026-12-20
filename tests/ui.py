"""Run with Playwright and Chromium. Synthetic telemetry stays in the test."""

from pathlib import Path
import base64, json, os, math, time
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
html = (root / "ui/index.html").read_text()
for key, path in [
    ("/*STYLE*/", "ui/style.css"),
    ("/*SCRIPT*/", "ui/app.js"),
    ("<!--BRAND-->", "assets/brand/traffic_limit_animated.svg"),
]:
    html = html.replace(key, (root / path).read_text())
for token, font in [
    ("__REGULAR__", "Regular"),
    ("__SEMI__", "SemiBold"),
    ("__STRONG__", "Bold"),
    ("__FONT__", "Medium"),
    ("__BOLD__", "ExtraBold"),
]:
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
        version="1.0.7",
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
        usage=dict(
            today="2026-12-20",
            daily=1632000000,
            monthly=24800000000,
            days={
                "2026-12-01": 19168000000,
                "2026-12-18": 4000000000,
                "2026-12-20": 1632000000,
            },
        ),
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
    for w, h in [
        (1360, 860),
        (1280, 820),
        (980, 680),
        (1200, 760),
        (960, 600),
        (800, 540),
    ]:
        p.set_viewport_size(dict(width=w, height=h))
        for i in range(5):
            p.locator("nav button").nth(i).click()
            if i == 2:
                assert p.evaluate("sent.at(-1)") == 'firewall:{"op":"list"}'
                p.evaluate("firewallResult({rules:[]})")
            assert p.locator("h1").inner_text() in [
                "Обзор",
                "Графики",
                "Приложения",
                "Ограничения",
                "Настройки",
            ]
            assert p.evaluate(
                "document.querySelector('aside').offsetHeight===innerHeight"
            )
            if os.getenv("PREVIEW"):
                p.wait_for_timeout(380)
                p.screenshot(path=f"{os.environ['PREVIEW']}/{w}-{i}.png")
            assert p.evaluate(
                'document.body.scrollWidth <= innerWidth && document.querySelector("main").scrollWidth <= document.querySelector("main").clientWidth+1'
            ), (w, i)
    assert p.evaluate(
        "downsample(Array.from({length:3600},(_,i)=>[i*1000,[i===8?44:0,i===9?10:0]]),3600)[0][1]"
    ) == [44, 10]
    p.set_viewport_size(dict(width=1360, height=860))
    p.locator("#theme button").nth(1).click()
    assert json.loads(p.evaluate("sent.at(-1)"))["themeMode"] == "light"
    sample["settings"]["themeMode"] = "light"
    p.evaluate("m=>receive(m)", sample)
    assert p.evaluate("document.documentElement.classList.contains('light')")
    p.locator("nav button").first.click()
    if os.getenv("PREVIEW"):
        p.wait_for_timeout(450)
        p.screenshot(path=f"{os.environ['PREVIEW']}/light.png")
    sample["settings"]["themeMode"] = "dark"
    p.evaluate("m=>receive(m)", sample)
    p.locator("nav button").last.click()
    for key in ["minimize", "maximize", "hide"]:
        p.click("#" + key)
        assert p.evaluate("sent.at(-1)") == "frame:" + key
    p.dblclick("#drag")
    assert p.evaluate("sent.at(-1)") == "frame:maximize"
    p.evaluate("setMaximized(true)")
    assert p.locator("#maximize").get_attribute("title") == "Восстановить"
    assert p.locator("#edges .top").is_hidden()
    p.evaluate("setMaximized(false)")
    assert p.locator("#edges .top").is_visible()
    assert "1.0.7" in p.locator("#version").inner_text()
    p.locator("#traySpeed").click()
    assert not json.loads(p.evaluate("sent.at(-1)"))["traySpeed"]
    p.locator("nav button").nth(3).click()
    assert p.locator("#monthlyLimit").input_value() == "300"
    # Quota reset is distinct from erasing statistics, and requires a click.
    before_reset = p.evaluate("sent.length")
    p.click("#resetLimits")
    assert p.locator("#cancelLimits").evaluate("b=>b===document.activeElement")
    assert not p.locator("#restoreLimits").is_checked()
    assert p.locator("#dailyAfter").inner_text().endswith("0.0 МБ")
    assert p.locator("#monthlyAfter").inner_text().endswith("0.0 МБ")
    if os.getenv("PREVIEW"):
        p.screenshot(path=f"{os.environ['PREVIEW']}/full.png")
    p.click("#cancelLimits")
    p.click("#resetLimits")
    p.keyboard.press("Escape")
    assert not p.locator("#limitDialog").is_visible()
    assert before_reset == p.evaluate("sent.length")
    p.click("#resetLimits")
    p.locator("#resetScope button").last.click()
    assert p.locator("#limitFrom").input_value() == "2026-12-20"
    p.fill("#limitTo", "2026-12-17")
    assert p.locator("#confirmLimits").is_disabled()
    p.fill("#limitFrom", "2026-12-14")
    assert p.locator("#confirmLimits").is_disabled()  # no traffic
    p.fill("#limitTo", "2026-12-21")
    assert p.locator("#confirmLimits").is_disabled()
    p.fill("#limitTo", "2026-12-19")
    p.fill("#limitFrom", "2026-12-18")
    p.evaluate("m=>receive(m)", sample)
    assert p.locator("#dailyAfter").inner_text() == "1.5 ГБ → 1.5 ГБ"
    assert p.locator("#monthlyAfter").inner_text() == "23.1 ГБ → 19.4 ГБ"
    if os.getenv("PREVIEW"):
        p.screenshot(path=f"{os.environ['PREVIEW']}/period.png")
    p.click("#confirmLimits")
    assert p.evaluate("sent.length") == before_reset + 1
    assert json.loads(p.evaluate("sent.at(-1).split('resetLimits:')[1]")) == {
        "scope": "period",
        "from": "2026-12-18",
        "to": "2026-12-19",
    }
    assert p.locator("#limitDialog").is_hidden()
    p.click("#resetLimits")
    p.click("#confirmLimits")
    assert p.evaluate("sent.at(-1)") == 'resetLimits:{"scope":"all","settings":false}'
    p.evaluate(
        "m=>receive({...m, usage:{...m.usage,daily:0,monthly:0,days:{}}})", sample
    )
    assert "0.0 МБ" in p.inner_text("#used3")
    assert "0.0 МБ" in p.inner_text("#used2")
    assert p.locator("#monthlyLimit").input_value() == "300"
    p.locator("nav button").first.click()
    assert "23.1 ГБ" in p.inner_text("#totals") and "0.0 МБ" in p.inner_text("#quota")
    assert p.locator("#resetLimits").is_hidden()
    p.locator("nav button").nth(3).click()
    p.click("#resetLimits")
    p.check("#restoreLimits")
    p.evaluate("m=>receive({...m,online:false})", sample)
    assert p.locator("#confirmLimits").is_disabled()
    p.evaluate("m=>receive(m)", sample)
    p.click("#confirmLimits")
    assert p.evaluate("sent.at(-1)") == 'resetLimits:{"scope":"all","settings":true}'
    for width, height in [(800, 540), (980, 680)]:
        p.set_viewport_size(dict(width=width, height=height))
        p.click("#resetLimits")
        p.locator("#resetScope button").last.click()
        p.evaluate(
            "m=>receive({...m,settings:{...m.settings,themeMode:'light'}})", sample
        )
        assert p.evaluate(
            "limitDialog.scrollWidth<=limitDialog.clientWidth+1 && confirmLimits.getBoundingClientRect().bottom<=innerHeight"
        )
        if os.getenv("PREVIEW"):
            p.screenshot(path=f"{os.environ['PREVIEW']}/period-{width}.png")
        p.click("#cancelLimits")
    p.set_viewport_size(dict(width=1360, height=860))
    p.evaluate("m=>receive(m)", sample)
    p.locator("#range0").press("ArrowRight")
    result = json.loads(p.evaluate("sent.at(-1)"))
    assert result["downloadLimit"] == 15.1 and result["monthlyLimit"] == 300, result
    p.fill("#uploadLimit", "27.5")
    p.press("#uploadLimit", "Enter")
    assert json.loads(p.evaluate("sent.at(-1)"))["uploadLimit"] == 27.5
    p.click("#enable")
    enabled = json.loads(p.evaluate("sent.at(-1)"))
    assert enabled["limitsEnabled"] and enabled["uploadLimit"] == 27.5
    assert "Включить" in p.locator("#enable").inner_text()
    sample["settings"] = enabled
    p.evaluate("m=>receive(m)", sample)
    assert "Отключить" in p.locator("#enable").inner_text()
    p.click("#enable")
    assert not json.loads(p.evaluate("sent.at(-1)"))["limitsEnabled"]
    sample["settings"]["limitsEnabled"] = False
    sample["notice"] = (
        "Лимит не действует. WinDivert, загрузка — ошибка открытия, код Windows 577"
    )
    p.evaluate("m=>receive(m)", sample)
    assert sample.pop("notice") == p.locator("#toast").inner_text()
    assert "Включить" in p.locator("#enable").inner_text()
    p.locator("nav button").nth(2).click()

    # Synthetic Windows adapter. Only native indices cross back for mutations.
    def fw(op, **kwargs):
        assert json.loads(p.evaluate("sent.at(-1).slice(9)")) == dict(op=op, **kwargs)

    def reply(**data):
        p.evaluate("d=>firewallResult(d)", data)

    fw("list")
    reply(rules=[])
    assert p.locator("#blockApp").is_disabled()
    p.locator("#rows .row").first.click()
    p.keyboard.press("ArrowDown")
    p.evaluate("m=>receive(m)", sample)
    assert "Telegram.exe" in p.locator("#rows [aria-selected=true]").inner_text()
    p.keyboard.press("ArrowUp")
    assert "chrome.exe" in p.locator("#rows [aria-selected=true]").inner_text()
    if os.getenv("PREVIEW"):
        p.wait_for_timeout(450)
        p.locator("#toast").wait_for(state="hidden")
        p.screenshot(path=f"{os.environ['PREVIEW']}/selected.png")
    p.click("#blockApp")
    fw("select", name="chrome.exe")
    paths = [r"C:\Программы\chrome.exe", r"D:\Chrome & Co\chrome.exe"]
    reply(name="chrome.exe", paths=paths, rules=[])
    assert p.locator("#ruleItems button").count() == 2
    if os.getenv("PREVIEW"):
        p.screenshot(path=f"{os.environ['PREVIEW']}/dialog.png")
    p.locator("#ruleItems button").last.click()
    fw("block", index=1)
    assert p.locator("#ruleItems button").last.is_disabled()
    rules = [[r"C:\apps\alt.exe", True, "other"], [paths[1], True, "selected"]]
    reply(
        name="chrome.exe",
        paths=paths,
        rules=rules,
        message="Правила блокировки добавлены",
    )
    assert p.locator("#ruleItems button").first.inner_text() == "Разблокировать"
    state = p.locator("#ruleItems [data-rule]").first
    assert "Нет подтверждения" in state.inner_text()
    assert "Другая копия" in p.inner_text("#ruleStatus")
    sample["firewall"] = dict(
        verified=["other"], errors={"selected": "WFP Add 0x00000005"}
    )
    p.evaluate("m=>receive(m)", sample)
    assert "0x00000005" in state.inner_text()
    sample["firewall"] = dict(verified=["selected"], errors={})
    p.evaluate("m=>receive(m)", sample)
    assert "IPv4 и IPv6" in state.inner_text()
    p.evaluate("m=>receive({...m,online:false})", sample)
    assert "Нет связи" in state.inner_text()
    p.evaluate("m=>receive(m)", sample)
    p.click("#closeRules")
    p.fill("#search", "Закрыто")
    assert p.locator("#blockApp").is_disabled()
    p.locator("#rows .row").first.click()
    p.click("#blockApp")
    fw("select", name="Закрыто.exe")
    reply(name="Закрыто.exe", paths=[], rules=rules)
    p.click("#browse")
    fw("browse")
    reply(name="Закрыто.exe", paths=[r"C:\Закрыто.exe"], rules=rules)
    p.click("#closeRules")
    p.fill("#search", "")
    p.evaluate("m=>receive({...m,apps:[],online:false})", sample)
    p.click("#allRules")
    fw("list")
    reply(rules=rules)
    p.locator("#ruleItems button").last.click()
    fw("unblock", index=1)
    reply(rules=rules[:1])
    assert p.locator("#ruleItems button").count() == 1
    long_path = "C:\\" + "Каталог " * 17 + "\\app.exe"
    reply(rules=[[long_path, False]] * 30)
    assert p.evaluate("ruleItems.scrollWidth <= ruleItems.clientWidth+1")
    assert p.locator("#ruleItems button").last.inner_text() == "Разблокировать"
    p.click("#closeRules")
    p.evaluate("m=>receive(m)", sample)
    p.click("#allRules")
    reply(
        rules=[
            [
                r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
                True,
                "edge",
            ]
        ]
    )
    assert "не подтверждены" in state.inner_text()
    sample["firewall"] = dict(verified=["edge"], errors={})
    p.evaluate("m=>receive(m)", sample)
    assert "Фильтры активны" in state.inner_text()
    if os.getenv("PREVIEW"):
        p.screenshot(path=f"{os.environ['PREVIEW']}/edge.png")
    p.click("#closeRules")
    p.evaluate("m=>receive(m)", sample)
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
