#!/usr/bin/env python3
"""Exercise update decisions in Chromium. The bridge never downloads or installs a release."""

import argparse
import json
from pathlib import Path
import re
import runpy
from time import perf_counter
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright


CURRENT = json.loads((Path(__file__).resolve().parents[1] / "package.json").read_text())["version"]
PREFIX, PATCH = CURRENT.rsplit(".", 1)
VERSION = f"{PREFIX}.{int(PATCH) + 1}"
DISABLED = "whisperbuddy.updates.disabled"
CHECK = "wb_check_updates"
INSTALL = "wb_install_update"
RELEASES = "wb_open_releases"


def calls(page, command):
    return page.evaluate(
        "cmd => fixture.calls.filter(c => c.name === cmd).map(c => c.args || {})", command
    )


def exercise(browser, bridge, url, artifacts, results, locale, scenario):
    start = perf_counter()
    es = locale == "es-ES"
    title = "Actualizaciones" if es else "Updates"
    view = {"width": 760, "height": 580} if es else {"width": 1280, "height": 900}
    page = browser.new_page(locale=locale, viewport=view)
    page.set_default_timeout(8_000)
    errors, external = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))

    def local_only(route):
        if urlsplit(route.request.url).netloc == urlsplit(url).netloc:
            route.continue_()
        else:
            external.append(route.request.resource_type)
            route.abort()

    page.context.route("**/*", local_only)
    history = {"id": "test-history", "title": "Project Aster", "profile": "meeting", "language": "auto",
               "createdAt": "2026-11-13T12:00:00Z", "endedAt": "2026-11-13T12:50:00Z"}
    data = {"turns": [], "controls": [], "savedMeetings": [history] if scenario in ("manual", "blocked") else []}
    offer = {"version": VERSION, "installable": scenario != "manual"}
    initial = {"availableUpdate": offer} if scenario != "current" else {}
    if scenario == "offline":
        initial["updateError"] = "network"
    page.add_init_script(
        f"({bridge['MOCK']})({json.dumps(data)}); Object.assign(fixture, {json.dumps(initial)});"
    )

    def button(name):
        return page.get_by_role("button", name=name, exact=True)

    dialog = page.get_by_role("dialog", name=title, exact=True)
    open_settings = button("Ajustes" if es else "Settings")
    window = page.get_by_role("tab", name="Ventana e idioma" if es else "Window & language", exact=True)
    review = button("Ver actualización" if es else "Review update")
    install = button("Instalar y reiniciar" if es else "Install and restart")
    refresh = button("Buscar actualizaciones" if es else "Check for updates")
    launch = page.get_by_role("checkbox", name="Buscar al abrir WhisperBuddy" if es else "Check when WhisperBuddy opens")

    def snapshot(name):
        assert page.evaluate("""() => document.documentElement.scrollWidth <= innerWidth + 1 &&
            document.documentElement.scrollHeight <= innerHeight + 1 &&
            [...document.querySelectorAll('dialog[open], .topbar')].every(el => el.scrollWidth <= el.clientWidth + 1)""")
        if artifacts:
            artifacts.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=artifacts / f"{locale}-{name}.png", animations="disabled")

    def settings():
        if scenario == "manual":
            open_settings.click()
        else:
            open_settings.press("Enter")
        window.click()
        expect(button(title)).to_be_in_viewport(ratio=1)
        if scenario == "manual":
            snapshot("settings")
        button(title).press("Enter")
        expect(dialog).to_be_visible()
        expect(dialog).to_contain_text(CURRENT)
        expect(page.locator("dialog[open]")).to_have_count(1)

    def return_to_settings():
        page.keyboard.press("Escape")
        expect(page.locator("dialog[open]")).to_have_count(1)
        expect(window).to_have_attribute("aria-selected", "true")
        expect(button(title)).to_be_focused()
        page.keyboard.press("Escape")
        expect(page.locator("dialog[open]")).to_have_count(0)
        expect(open_settings).to_be_focused()

    try:
        page.goto(url, wait_until="networkidle")
        page.wait_for_function("fixture.calls.some(c => c.name === 'wb_check_updates')")
        assert calls(page, CHECK) == [{}]
        assert not calls(page, INSTALL) and not calls(page, RELEASES)
        if scenario == "current":
            expect(review).not_to_be_visible()
            settings()
            expect(dialog).to_contain_text(re.compile("al día|actualizada" if es else "up to date", re.I))
            expect(install).not_to_be_visible()
            expect(launch).to_be_checked()
            snapshot("current")
            launch.uncheck()
            page.wait_for_function("key => localStorage.getItem(key) === '1'", arg=DISABLED)
            page.reload(wait_until="networkidle")
            expect(review).not_to_be_visible()
            settings()
            expect(launch).not_to_be_checked()
            assert not calls(page, CHECK)
            snapshot("disabled")
            page.evaluate("offer => fixture.availableUpdate = offer", offer)
            refresh.click()
            expect(install).to_be_visible()
            expect(launch).not_to_be_checked()
            assert calls(page, CHECK) == [{}] and not calls(page, INSTALL)
            launch.check()
            page.wait_for_function("key => localStorage.getItem(key) !== '1'", arg=DISABLED)
        elif scenario == "offline":
            expect(review).not_to_be_visible()
            settings()
            expect(dialog.get_by_role("alert")).to_contain_text(re.compile("conexión" if es else "connection", re.I))
            expect(install).not_to_be_visible()
            snapshot("offline")
            page.evaluate("fixture.updateError = null")
            refresh.click()
            expect(install).to_be_visible()
            assert len(calls(page, CHECK)) >= 2 and not calls(page, INSTALL)
        elif scenario == "blocked":
            expect(review).to_be_visible()
            page.get_by_role("button", name=re.compile("^Project Aster")).click()
            expect(review).not_to_be_visible()
            settings()
            expect(install).to_be_disabled()
            expect(dialog).to_contain_text("Vuelve a la biblioteca" if es else "Return to the library")
            snapshot("blocked")
            return_to_settings()
            assert not calls(page, INSTALL)
        else:
            expect(review).to_be_in_viewport(ratio=1)
            snapshot("manual-banner" if scenario == "manual" else "banner")
            if scenario == "manual":
                button("Ahora no" if es else "Not now").click()
                expect(review).not_to_be_visible()
                settings()
                expect(launch).to_be_checked()
                expect(install).not_to_be_visible()
                expect(dialog).to_contain_text(VERSION)
                assert not calls(page, RELEASES)
                snapshot("manual")
                button("Ver en GitHub" if es else "View on GitHub").click()
                assert calls(page, RELEASES) == [{}] and not calls(page, INSTALL)
                return_to_settings()
            else:
                review.press("Enter")
                expect(dialog).to_be_visible()
                page.keyboard.press("Escape")
                expect(page.locator("dialog[open]")).to_have_count(0)
                expect(review).to_be_focused()
                review.click()
                dialog.get_by_role("button", name="Cerrar" if es else "Close", exact=True).click()
                expect(page.locator("dialog[open]")).to_have_count(0)
                expect(review).to_be_focused()
                review.press("Enter")
                expect(dialog).to_contain_text(VERSION)
                expect(install).to_be_in_viewport(ratio=1)
                snapshot("available")
                assert not calls(page, INSTALL)
                page.evaluate("fixture.installError = 'verification'")
                install.click()
                expect(dialog.get_by_role("alert")).to_contain_text("verificar" if es else "verify")
                expect(install).not_to_be_visible()
                snapshot("verification")
                assert calls(page, INSTALL) == [{"version": VERSION}]
                assert not calls(page, RELEASES)
                page.evaluate("fixture.installError = null")
                refresh.click()
                expect(install).to_be_enabled()
                assert calls(page, INSTALL) == [{"version": VERSION}]
                page.keyboard.press("Escape")
                expect(review).to_be_focused()
                review.press("Enter")
                install.click()
                expect(launch).to_be_disabled()
                expect(button("Actualizando…" if es else "Updating…")).to_be_disabled()
                page.keyboard.press("Escape")
                expect(dialog).to_be_visible()
                snapshot("installing")
                assert calls(page, INSTALL) == [{"version": VERSION}] * 2
        assert not errors and not external and len(page.context.pages) == 1, (errors, external)
        bridge["check"](results, f"Updates {scenario} {locale} {view['width']} × {view['height']}", start)
    finally:
        page.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    bridge = runpy.run_path(str(Path(__file__).with_name("test-whisperbuddy-ui.py")))
    results = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        try:
            for locale in ("es-ES", "en-US"):
                for scenario in ("current", "offline", "manual", "blocked", "install"):
                    exercise(browser, bridge, args.url, args.artifacts, results, locale, scenario)
        finally:
            browser.close()
    if args.artifacts:
        evidence = {"environment": "Chromium / simulated native updates", "results": results}
        (args.artifacts / "updates.json").write_text(json.dumps(evidence, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
