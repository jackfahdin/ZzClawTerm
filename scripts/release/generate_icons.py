"""Regenerate checked-in icons on Linux with PyGObject, librsvg and Pillow."""

from pathlib import Path
import xml.etree.ElementTree as ET

import gi
from PIL import Image

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "docs-site/static/img/zzclawterm.svg"
APP = ROOT / "crates/zzclawterm-app"
ICONS = APP / "resources/icons"
SVG = "http://www.w3.org/2000/svg"


def render(svg: bytes) -> Image.Image:
    loader = GdkPixbuf.PixbufLoader.new_with_type("svg")
    loader.set_size(1024, 1024)
    loader.write(svg)
    loader.close()
    pixels = loader.get_pixbuf()
    return Image.frombytes("RGBA", (1024, 1024), pixels.get_pixels(), "raw",
                           "RGBA", pixels.get_rowstride())


def monochrome_mark(svg: bytes) -> bytes:
    # The UI supplies the foreground color; the native renderer supplies the tile.
    ET.register_namespace("", SVG)
    source = ET.fromstring(svg)
    paths = source.findall(f"{{{SVG}}}g[@id='mark']/{{{SVG}}}path")
    if not paths:
        raise ValueError("Missing application mark paths")
    mark = ET.Element(f"{{{SVG}}}svg", viewBox=source.attrib["viewBox"])
    for path in paths:
        ET.SubElement(mark, f"{{{SVG}}}path", fill="currentColor", d=path.attrib["d"])
    ET.indent(mark)
    return ET.tostring(mark, encoding="utf-8") + b"\n"


def main() -> None:
    svg = SOURCE.read_bytes()
    mark = monochrome_mark(svg)
    tile = render(svg)
    symbol = render(mark)
    (APP / "assets/icons/logo.svg").write_bytes(mark)
    for size in (32, 64, 128, 256, 512):
        tile.resize((size, size), Image.Resampling.LANCZOS).save(ICONS / f"{size}x{size}.png")
    tile.save(ICONS / "icon.ico", sizes=[(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)])
    tile.save(ICONS / "icon.icns")

    # Match the runtime Dock inset and keep the menu bar template alpha-only.
    dock = Image.new("RGBA", tile.size)
    dock.paste(tile.resize((820, 820), Image.Resampling.LANCZOS), (102, 102))
    dock.save(APP / "resources/icons-macos/icon.icns")
    tray = Image.new("RGBA", (36, 36))
    alpha = symbol.getchannel("A")
    alpha = alpha.crop(alpha.getbbox())
    alpha.thumbnail((32, 32), Image.Resampling.LANCZOS)
    tray.paste((0, 0, 0, 255), ((36 - alpha.width) // 2, (36 - alpha.height) // 2), alpha)
    tray.save(ICONS / "tray-template.png")


if __name__ == "__main__":
    main()
