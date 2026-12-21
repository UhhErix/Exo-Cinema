from __future__ import annotations

import subprocess
import os
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

REPO = Path(__file__).resolve().parent.parent
OUT = REPO / "brand" / "discord"

DEFAULT_INTER = REPO.parent / "ExoLauncher" / "ExoLauncher" / "Assets" / "Fonts" / "Inter-Variable.ttf"
INTER = Path(os.environ.get("EXO_INTER_FONT", DEFAULT_INTER))


def _font(size: int, weight: int, opsz: int) -> ImageFont.FreeTypeFont:
    """Inter at `size` px, its weight and optical size set (14 is the text cut, 32 the Display cut)."""
    f = ImageFont.truetype(str(INTER), size)
    f.set_variation_by_axes([opsz, weight])
    return f


def banner() -> Image.Image:
    """The releases channel's banner, as Exo Launcher's banner-browser-releases-v3: the icon, the name and one line."""
    # Measured from that banner: the icon 212 px at (78, 94); the name in Inter Display 67 px on a baseline at 195 and
    # the line in Inter's text cut 40 px, gray 157, on one at 253, both starting at x 338 (drawn from 334, Inter's side bearing); black with a light of about 17 along
    # the top.
    w, h = 1200, 400
    img = Image.new("RGBA", (w, h), (2, 2, 2, 255))
    glow = Image.new("L", (w, h), 0)
    d = ImageDraw.Draw(glow)
    d.ellipse([-300, -420, 1500, 230], fill=17)
    d.ellipse([60, -160, 700, 200], fill=8)
    img.paste((255, 255, 255, 255), (0, 0, w, h), glow.filter(ImageFilter.GaussianBlur(110)))
    icon = Image.open(OUT / "exo-cinema-icon.png").convert("RGBA").resize((212, 212), Image.LANCZOS)
    shade = Image.new("L", (w, h), 0)
    shade.paste(icon.getchannel("A"), (78, 104))
    img.paste((0, 0, 0, 255), (0, 0, w, h), shade.filter(ImageFilter.GaussianBlur(18)).point(lambda v: v * 0.8))
    img.alpha_composite(icon, (78, 94))
    t = ImageDraw.Draw(img)
    t.text((334, 195), "Exo Cinema releases", font=_font(67, 650, 32), fill=(255, 255, 255, 255), anchor="ls")
    t.text((334, 253), "New builds, delivered automatically", font=_font(40, 400, 14), fill=(157, 157, 160, 255), anchor="ls")
    return img.convert("RGB")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    generator = REPO / "native-ui" / "crates" / "exo-kit" / "tools" / "app-icons.mjs"
    subprocess.run(["node", str(generator)], check=True)
    av = Image.open(OUT / "exo-cinema-avatar.png").convert("RGBA")
    banner().save(OUT / "banner-cinema-releases-v3.png", optimize=True)

    # As Discord shows the avatar: cropped to circles on its dark theme, next to Exo Browser's for comparison.
    sheet = Image.new("RGBA", (760, 300), (49, 51, 56, 255))
    browser = REPO.parent / "ExoBrowser" / ".github" / "discord" / "exo-browser-avatar.png"
    rows = [av] + ([Image.open(browser).convert("RGBA")] if browser.exists() else [])
    for r, src in enumerate(rows):
        x = 20
        for s in (128, 80, 40, 32):
            a = src.resize((s, s), Image.LANCZOS)
            m = Image.new("L", (s * 4, s * 4), 0)
            ImageDraw.Draw(m).ellipse([0, 0, s * 4 - 1, s * 4 - 1], fill=255)
            a.putalpha(ImageChops.multiply(a.getchannel("A"), m.resize((s, s), Image.LANCZOS)))
            sheet.alpha_composite(a, (x, 10 + r * 145 + (128 - s) // 2))
            x += s + 40
    sheet.save(REPO / "tools" / "discord-check.png")
    print("ok")


if __name__ == "__main__":
    main()
