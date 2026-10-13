"""The picture scripts' headless Chrome: shoot(html, png, width, height) writes the page as a PNG at 2x and 144 dpi, so
Preview shows it at real size. Its own profile, mock keychain, basic password store; killed as soon as the PNG is
written (it does not always exit by itself). No window: nothing shows on the screen."""
import os
import shutil
import subprocess
import tempfile
import time

CHROME = os.environ.get("CHROME") or os.path.expanduser("~/.cache/chrome-headless-shell/current")   # no updater


def shoot(html_path, png, width, height):
    """Shoots file html_path at width x height CSS px into png; stops the run when Chrome wrote nothing."""
    if os.path.exists(png):
        os.remove(png)
    profile = tempfile.mkdtemp(prefix="mock-chrome-")
    chrome = subprocess.Popen([CHROME, "--headless=new", "--disable-gpu", "--use-mock-keychain", "--password-store=basic",
                               f"--user-data-dir={profile}", "--hide-scrollbars", "--force-device-scale-factor=2",
                               f"--window-size={width},{height}", f"--screenshot={png}", "file://" + html_path],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(60):
        if os.path.exists(png) and os.path.getsize(png) > 0 or chrome.poll() is not None:
            break                                  # shot, or Chrome stopped with nothing written
        time.sleep(0.5)
    time.sleep(1)
    chrome.kill()
    subprocess.run(["pkill", "-f", f"user-data-dir={profile}"])
    shutil.rmtree(profile, ignore_errors=True)
    if not os.path.exists(png):
        raise SystemExit("no screenshot written")
    subprocess.run(["sips", "-s", "dpiWidth", "144", "-s", "dpiHeight", "144", png], stdout=subprocess.DEVNULL)
