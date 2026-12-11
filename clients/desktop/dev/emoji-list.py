#!/usr/bin/env python3
"""Make the emoji picker's list, assets/emoji.txt, and the web app's copy
(room/static/emoji.txt), the same list.

    python3 clients/desktop/dev/emoji-list.py EMOJI-TEST.txt [FONT.ttf]

EMOJI-TEST.txt is Unicode's emoji-test.txt
(https://unicode.org/Public/emoji/latest/emoji-test.txt). The list keeps the
fully-qualified emoji without skin tones, in Unicode's order, that the
Linux build's font (RoomEmoji.ttf, emoji-font.py) can draw: a single code
point in its cmap, a sequence among its ligatures. Each line is the group,
the emoji and its name, split by tabs. Needs fontTools; run it again when
the font changes.
"""

import sys
from pathlib import Path

from fontTools.ttLib import TTFont

ASSETS = Path(__file__).resolve().parents[1] / "assets"
FONT = ASSETS / "linux" / "RoomEmoji.ttf"
OUT = ASSETS / "emoji.txt"
WEB = ASSETS.parents[1] / "room" / "static" / "emoji.txt"
TONES = range(0x1F3FB, 0x1F400)
VS16 = 0xFE0F


def sequences(font: TTFont) -> set[tuple[str, ...]]:
    """The glyph sequences the font joins into one picture."""
    found = set()
    for lookup in font["GSUB"].table.LookupList.Lookup:
        for sub in lookup.SubTable:
            for first, ligatures in getattr(sub, "ligatures", {}).items():
                for lig in ligatures:
                    found.add((first, *lig.Component))
    return found


def drawable(cps: list[int], cmap: dict, joined: set) -> bool:
    for form in (cps, [c for c in cps if c != VS16]):
        glyphs = [cmap.get(c) for c in form]
        if None in glyphs:
            continue
        if len(glyphs) == 1 or tuple(glyphs) in joined:
            return True
    return False


def rows(test: str, font: TTFont):
    cmap, joined = font.getBestCmap(), sequences(font)
    group = ""
    for line in Path(test).read_text(encoding="utf-8").splitlines():
        if line.startswith("# group:"):
            group = line.split(":", 1)[1].strip()
            continue
        if not line or line.startswith("#") or "; fully-qualified" not in line:
            continue
        codes, rest = line.split(";", 1)
        cps = [int(c, 16) for c in codes.split()]
        if any(c in TONES for c in cps) or group == "Component" or not drawable(cps, cmap, joined):
            continue
        name = rest.split("#", 1)[1].split(None, 2)[2]
        yield f"{group}\t{''.join(map(chr, cps))}\t{name}"


def main(test: str, font: str) -> None:
    lines = list(rows(test, TTFont(font)))
    for out in (OUT, WEB):
        out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(lines)} emoji in {OUT.relative_to(ASSETS.parent)}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else str(FONT))
