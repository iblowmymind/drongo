#!/usr/bin/env bash
# Regenerate the programs' icons from scripts/icon.svg.  Drongo Manager's:
#
#   packaging/icon.icns  the macOS app's (scripts/package.sh)
#   packaging/icon.res   the Windows program's, as a compiled resource that
#                        manager/build.rs hands to the linker
#
# and Drongo Client's, the same bird on blue: packaging/client.icns,
# packaging/client.res and client/src/ui/icon-256.png.
#
# Needs rsvg-convert and Python with Pillow.
set -euo pipefail
cd "$(dirname "$0")/.."

# icons NAME: the picture on standard input as packaging/NAME.icns and
# packaging/NAME.res.
icons() {
  python3 -c '
import io, struct, sys
from PIL import Image

name = sys.argv[1]
im = Image.open(sys.stdin.buffer).convert("RGBA")


def scaled(image, size, form, **how):
    b = io.BytesIO()
    image.resize((size, size), Image.LANCZOS).save(b, form, **how)
    return b.getvalue()


# macOS icons are a plate of about 824 px centred on a 1024 px canvas:
# without the clear border it looks larger than the icons beside it.
mac = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
plate = im.resize((824, 824), Image.LANCZOS)
mac.paste(plate, (100, 100), plate)
# 16, 32, 128, 256 and 512 points at 1x and 2x, as iconutil writes them.
parts = b""
for tag, size in [("icp4", 16), ("icp5", 32), ("ic11", 32), ("ic12", 64), ("ic07", 128),
                  ("ic13", 256), ("ic08", 256), ("ic14", 512), ("ic09", 512), ("ic10", 1024)]:
    png = scaled(mac, size, "PNG", optimize=True)
    parts += tag.encode() + struct.pack(">I", len(png) + 8) + png
with open(f"packaging/{name}.icns", "wb") as f:
    f.write(b"icns" + struct.pack(">I", len(parts) + 8) + parts)


def resource(kind, name, data):
    head = struct.pack("<IIHHHHIHHII", len(data), 32, 0xFFFF, kind, 0xFFFF, name, 0, 0x1010, 0x409, 0, 0)
    return head + data + bytes(-len(data) % 4)


# A .res file: an empty resource, each picture (RT_ICON, 3), and the icon
# that lists them (RT_GROUP_ICON, 14).
sizes = [16, 24, 32, 48, 64, 128, 256]
pictures, group = b"", struct.pack("<HHH", 0, 1, len(sizes))
for n, size in enumerate(sizes, 1):
    ico = scaled(im, size, "ICO", sizes=[(size, size)])
    pictures += resource(3, n, ico[22:])
    group += ico[6:18] + struct.pack("<H", n)
with open(f"packaging/{name}.res", "wb") as f:
    f.write(struct.pack("<IIHHHHIHHII", 0, 32, 0xFFFF, 0, 0xFFFF, 0, 0, 0, 0, 0, 0) + pictures + resource(14, 1, group))
' "$1"
}

# The colors of the ground, from its top to its bottom.
blue() {
  sed -e 's/rgb(158,189,145)/rgb(122,164,222)/' -e 's/rgb(52,99,45)/rgb(20,66,148)/' scripts/icon.svg
}

rsvg-convert -w 1024 -h 1024 scripts/icon.svg | icons icon
blue | rsvg-convert -w 1024 -h 1024 | icons client
blue | rsvg-convert -w 256 -h 256 -o client/src/ui/icon-256.png
