import os
import time
from playwright.sync_api import sync_playwright

SCREENSHOTS_DIR = "/home/hao/orca/projects/voice-to-text/prototype/screenshots"
PROTOTYPE_DIR = "/home/hao/orca/projects/voice-to-text/prototype"

os.makedirs(SCREENSHOTS_DIR, exist_ok=True)

def capture_all():
    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True)

        # -------------------------------------------------------------
        # 1. Desktop Screenshots (1440x900)
        # -------------------------------------------------------------
        desktop_page = browser.new_page(viewport={"width": 1440, "height": 900}, device_scale_factor=2)
        desktop_url = f"file://{PROTOTYPE_DIR}/desktop.html"
        desktop_page.goto(desktop_url)
        time.sleep(0.5)

        # 1.1 Desktop Ready (Idle)
        desktop_page.evaluate("setPillState('ready')")
        time.sleep(0.3)
        desktop_page.screenshot(path=f"{SCREENSHOTS_DIR}/01-desktop-ready.png")
        print("Captured: 01-desktop-ready.png")

        # 1.2 Desktop Recording Waveform
        desktop_page.evaluate("setPillState('recording')")
        time.sleep(0.6)
        desktop_page.screenshot(path=f"{SCREENSHOTS_DIR}/02-desktop-recording.png")
        print("Captured: 02-desktop-recording.png")

        # 1.3 Desktop Transcribing
        desktop_page.evaluate("setPillState('transcribing')")
        time.sleep(0.4)
        desktop_page.screenshot(path=f"{SCREENSHOTS_DIR}/03-desktop-transcribing.png")
        print("Captured: 03-desktop-transcribing.png")

        # 1.4 Desktop Success / Injected
        desktop_page.evaluate("setPillState('success')")
        time.sleep(0.5)
        desktop_page.screenshot(path=f"{SCREENSHOTS_DIR}/04-desktop-success.png")
        print("Captured: 04-desktop-success.png")

        # 1.5 Desktop Retry Toast Error
        desktop_page.evaluate("setPillState('ready')")
        desktop_page.evaluate("showRetryToast()")
        time.sleep(0.5)
        desktop_page.screenshot(path=f"{SCREENSHOTS_DIR}/05-desktop-retry-toast.png")
        print("Captured: 05-desktop-retry-toast.png")

        desktop_page.close()

        # -------------------------------------------------------------
        # 2. Mobile Screenshots (1100x960)
        # -------------------------------------------------------------
        mobile_page = browser.new_page(viewport={"width": 1100, "height": 960}, device_scale_factor=2)
        mobile_url = f"file://{PROTOTYPE_DIR}/mobile.html"
        mobile_page.goto(mobile_url)
        time.sleep(0.5)

        # 2.1 Mobile Chat + Gboard + Floating Bar Idle
        mobile_page.evaluate("setMobileBarState('idle')")
        time.sleep(0.3)
        mobile_page.screenshot(path=f"{SCREENSHOTS_DIR}/06-mobile-chat-gboard-idle.png")
        print("Captured: 06-mobile-chat-gboard-idle.png")

        # 2.2 Mobile Recording Waveform
        mobile_page.evaluate("setMobileBarState('recording')")
        time.sleep(0.6)
        mobile_page.screenshot(path=f"{SCREENSHOTS_DIR}/07-mobile-recording.png")
        print("Captured: 07-mobile-recording.png")

        # 2.3 Mobile Retry State
        mobile_page.evaluate("setMobileBarState('retry')")
        time.sleep(0.4)
        mobile_page.screenshot(path=f"{SCREENSHOTS_DIR}/08-mobile-retry-bar.png")
        print("Captured: 08-mobile-retry-bar.png")

        # 2.4 Mobile Settings & Permissions Screen
        mobile_page.evaluate("toggleMobileScreen()")
        time.sleep(0.5)
        mobile_page.screenshot(path=f"{SCREENSHOTS_DIR}/09-mobile-permissions.png")
        print("Captured: 09-mobile-permissions.png")

        mobile_page.close()

        # -------------------------------------------------------------
        # 3. Master Showcase Index - Split Comparison (1680x1050)
        # -------------------------------------------------------------
        showcase_page = browser.new_page(viewport={"width": 1680, "height": 1050}, device_scale_factor=2)
        index_url = f"file://{PROTOTYPE_DIR}/index.html"
        showcase_page.goto(index_url)
        time.sleep(0.5)
        showcase_page.evaluate("switchView('split')")
        time.sleep(0.8)
        showcase_page.screenshot(path=f"{SCREENSHOTS_DIR}/10-showcase-split-view.png")
        print("Captured: 10-showcase-split-view.png")

        showcase_page.close()
        browser.close()

    print("All screenshots successfully captured in:", SCREENSHOTS_DIR)

if __name__ == "__main__":
    capture_all()
