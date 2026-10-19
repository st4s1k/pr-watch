"""The picture scripts' headless Chrome: shoot(html, png, width, height) writes the page as a PNG at 2x and 144 dpi, so
Preview shows it at real size. Its own profile, mock keychain, basic password store; killed as soon as the PNG is
written (it does not always exit by itself). No window: nothing shows on the screen."""
import os
import shutil
import struct
import subprocess
import tempfile
import time
import zlib

CHROME = os.environ.get("CHROME") or os.path.expanduser("~/.cache/chrome-headless-shell/current")   # no updater


def set_dpi(png, dpi=144):
    """Writes <dpi> into the PNG (one pHYs chunk, after IHDR), so Preview shows it at real size; no sips (Mac only)."""
    with open(png, "rb") as f:
        data = f.read()
    out, at = [data[:8]], 8
    while at < len(data):
        size = struct.unpack(">I", data[at:at + 4])[0]
        kind, end = data[at + 4:at + 8], at + 12 + size
        if kind != b"pHYs":                                    # an old one is dropped
            out.append(data[at:end])
        if kind == b"IHDR":
            per_metre = round(dpi / 0.0254)
            body = b"pHYs" + struct.pack(">IIB", per_metre, per_metre, 1)
            out.append(struct.pack(">I", 9) + body + struct.pack(">I", zlib.crc32(body)))
        at = end
    with open(png, "wb") as f:
        f.write(b"".join(out))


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
    set_dpi(png)
