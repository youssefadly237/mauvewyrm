#!/usr/bin/env python3
"""Build assets/fonts/mauvewyrm-icons.ttf and its LICENSE.txt.

Source: --source, else pinned Nerd Fonts v3.4.0 download,
else locally installed JetBrainsMono Nerd Font. Requires fontTools.
"""

import argparse
import io
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT_FONT = ROOT / "assets" / "fonts" / "mauvewyrm-icons.ttf"
OUT_LICENSE = ROOT / "assets" / "fonts" / "LICENSE.txt"
UI_RS = ROOT / "src" / "ui.rs"
FAMILY = "Mauvewyrm Icons"

# Icon name -> codepoint (decimal). Names mirror src/ui.rs ICON_* consts.
ICONS = {
    "KEYBOARD": 0xF11C,
    "MOUSE": 0xF037D,
    "CLICK": 0xF0CFD,
    "DISC": 0xEDE9,
    "TERMINAL": 0xEA85,
    "LIST": 0xEB16,
    "LAYERS": 0xEBD2,
    "TIMER": 0xF051B,
    "GEAR": 0xEAF8,
    "SAVE": 0xEB4B,
    "TRASH": 0xEA81,
    "COPY": 0xEBCC,
    "CHECK": 0xEAB2,
    "CLOSE": 0xEA76,
    "ADD": 0xEA60,
    "REFRESH": 0xEB37,
    "BAN": 0xF05E,
    "LOCK": 0xF023,
    "PLAY": 0xEB2C,
    "PAUSE": 0xEAD1,
    "NEXT": 0xF04AD,
    "PREV": 0xF04AE,
    "STOP": 0xEBA5,
    "VOLUME_UP": 0xF028,
    "VOLUME_DOWN": 0xF027,
    "MUTE": 0xEB24,
    "BRIGHTNESS": 0xF00DE,
    "EMAIL": 0xF01EE,
    "HOME": 0xE617,
    "CALCULATOR": 0xF1EC,
    "STAR": 0xF005,
    "SEARCH": 0xEA6D,
    "HISTORY": 0xEA82,
    "BOOKMARK": 0xEAA5,
    "PULSE": 0xEB31,
    "DASHBOARD": 0xEACD,
    "DESKTOP": 0xF108,
    "ZOOM_IN": 0xEB81,
    "ZOOM_OUT": 0xEB82,
    "UNDO": 0xF0E2,
    "MOUSE_VARIANT": 0xF037F,
    "PALETTE": 0xF03D8,
    "MOUSE_MOVE_UP": 0xF1551,
    "MOUSE_MOVE_DOWN": 0xF1550,
    "CHROME_CLOSE": 0xEAB8,
    "BRIGHTNESS_LOW": 0xF00DB,
    "LOCK_COD": 0xEA75,
    "ARROW_LEFT": 0xF060,
    "ARROW_RIGHT": 0xF061,
    "ARROW_UP": 0xF062,
    "ARROW_DOWN": 0xF063,
    "ARROWS_UP_DOWN": 0xF07D,
    "ARROWS_LEFT_RIGHT": 0xF07E,
    "APPLE": 0xF179,
    "WINDOWS11": 0xE8E5,
    "LINUX": 0xF17C,
}

PINNED_TAG = "v3.4.0"
NF_ZIP_URL = f"https://github.com/ryanoasis/nerd-fonts/releases/download/{PINNED_TAG}/JetBrainsMono.zip"
JETBRAINS_OFL_URL = (
    "https://raw.githubusercontent.com/JetBrains/JetBrainsMono/master/OFL.txt"
)
NERD_FONTS_LICENSE_URL = (
    "https://raw.githubusercontent.com/ryanoasis/nerd-fonts/master/LICENSE"
)


def check_ui_consts():
    text = UI_RS.read_text()
    found = {
        name: int(cp, 16)
        for name, cp in re.findall(
            r"pub const ICON_(\w+): char = '\\u\{([0-9a-f]+)\}'", text
        )
    }
    if found != ICONS:
        print("error: ICON_* consts in src/ui.rs drift from this script:")
        for k in sorted(set(found) | set(ICONS)):
            if found.get(k) != ICONS.get(k):
                print(f"  {k}: ui.rs={found.get(k)} script={ICONS.get(k)}")
        sys.exit(1)


def installed_font():
    fc = shutil.which("fc-match")
    if not fc:
        return None
    try:
        out = subprocess.run(
            [fc, "-f", "%{file}", "JetBrainsMono Nerd Font:style=Regular"],
            capture_output=True,
            text=True,
            timeout=30,
            check=False,
        ).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return None
    return Path(out) if out and Path(out).exists() else None


def download_font():
    print(f"downloading {NF_ZIP_URL} ...")
    data = urllib.request.urlopen(NF_ZIP_URL, timeout=300).read()
    zf = zipfile.ZipFile(io.BytesIO(data))
    member = next(
        n for n in zf.namelist() if n.endswith("JetBrainsMonoNerdFont-Regular.ttf")
    )
    tmp = Path(tempfile.mkdtemp()) / "JetBrainsMonoNerdFont-Regular.ttf"
    tmp.write_bytes(zf.read(member))
    return tmp


def fetch_text(url):
    try:
        return urllib.request.urlopen(url, timeout=60).read().decode("utf-8", "replace")
    except OSError as e:  # offline fallback: header in LICENSE.txt still attributes
        print(f"warning: could not fetch {url}: {e}")
        return ""


def fetch_nerd_license():
    text = fetch_text(NERD_FONTS_LICENSE_URL)
    if text:
        return text
    gh = shutil.which("gh")
    if gh:
        try:
            out = subprocess.run(
                [
                    gh,
                    "api",
                    "repos/ryanoasis/nerd-fonts/contents/LICENSE",
                    "--jq",
                    ".content",
                ],
                capture_output=True,
                text=True,
                timeout=60,
                check=False,
            )
            if out.returncode == 0 and out.stdout.strip():
                import base64

                return base64.b64decode(out.stdout).decode("utf-8", "replace")
        except (OSError, subprocess.SubprocessError) as e:
            print(f"warning: gh api license fetch failed: {e}")
    return ""


def build_license(source_font):
    local_ofl = source_font.parent / "OFL.txt"
    jetbrains = (
        local_ofl.read_text(encoding="utf-8", errors="replace")
        if local_ofl.exists()
        else fetch_text(JETBRAINS_OFL_URL)
    )
    nerd = fetch_nerd_license()
    parts = [
        "Icon font attribution",
        "=====================",
        "",
        "mauvewyrm-icons.ttf is a subset of JetBrainsMono Nerd Font Regular",
        "(JetBrains Mono with the Nerd Fonts patch applied), reduced to the",
        "codepoints in scripts/build-icons.py and renamed to the family",
        '"Mauvewyrm Icons". It is generated; do not edit by hand.',
        "",
        "Upstream sources:",
        "- JetBrains Mono: https://github.com/JetBrains/JetBrainsMono",
        "  Copyright 2020 The JetBrains Mono Project Authors",
        "- Nerd Fonts: https://github.com/ryanoasis/nerd-fonts",
        "  Copyright (c) 2014 Ryan L McIntyre",
        "",
        "Both are licensed under the SIL Open Font License 1.1.",
        "Full license texts follow.",
        "",
        "======================================================================",
        "JetBrains Mono (SIL Open Font License 1.1)",
        "======================================================================",
        "",
        jetbrains.rstrip(),
        "",
        "======================================================================",
        "Nerd Fonts (SIL Open Font License 1.1)",
        "======================================================================",
        "",
        nerd.rstrip()
        or "(see https://github.com/ryanoasis/nerd-fonts/blob/master/LICENSE)",
        "",
    ]
    return "\n".join(parts)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", help="path to JetBrainsMonoNerdFont-Regular.ttf")
    args = ap.parse_args()

    check_ui_consts()

    if args.source:
        source = Path(args.source)
    else:
        try:
            source = download_font()
        except (OSError, zipfile.BadZipFile, StopIteration) as e:
            print(
                f"warning: pinned download failed ({e}); falling back to installed font"
            )
            source = installed_font()
            if source is None:
                print("error: no source font available")
                return 1
            marker = source.parent / ".nerdfont-version"
            if marker.exists():
                version = marker.read_text(encoding="utf-8").strip()
                if version != PINNED_TAG:
                    print(
                        f"warning: installed font is {version}, pinned is {PINNED_TAG}"
                    )
            print(f"using installed font: {source}")

    from fontTools import subset
    from fontTools.ttLib import TTFont

    font = TTFont(str(source))
    opts = subset.Options()
    opts.layout_features = []
    opts.hinting = False
    opts.desubroutinize = True
    ss = subset.Subsetter(options=opts)
    ss.populate(unicodes=list(ICONS.values()))
    ss.subset(font)

    name = font["name"]
    for nid, val in [(1, FAMILY), (4, FAMILY), (6, "MauvewyrmIcons"), (16, FAMILY)]:
        for plat, enc, lang in [(3, 1, 0x409), (1, 0, 0)]:
            name.setName(val, nid, plat, enc, lang)

    OUT_FONT.parent.mkdir(parents=True, exist_ok=True)
    font.save(str(OUT_FONT))

    check = TTFont(str(OUT_FONT))
    cmap = check.getBestCmap() or {}
    missing = [k for k, v in ICONS.items() if v not in cmap]
    if missing:
        print(f"error: subset missing {missing}")
        return 1

    OUT_LICENSE.write_text(build_license(source), encoding="utf-8")
    legacy = OUT_FONT.parent / "LICENSE-jetbrainsmono-ofl.txt"
    if legacy.exists():
        legacy.unlink()
    print(f"wrote {OUT_FONT} ({OUT_FONT.stat().st_size} bytes, {len(cmap)} glyphs)")
    print(f"wrote {OUT_LICENSE}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
