"""Writes the web app's icons (room/icons.py) as SVG files for the desktop
app, with the stroke the web app's stylesheet gives them (base.css), so both
draw the same glyphs. Icons drawn here alone, such as the window buttons,
are left as they are. Run after changing an icon, with the project's
Python, which has Flask (room/icons.py is imported through the package):

    .venv/bin/python clients/desktop/dev/icons.py
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT))

from room.icons import PATHS  # noqa: E402

OUT = ROOT / "clients/desktop/assets/icons"
HEAD = (
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" '
    'stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'
)


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    # Only what this wrote before, by its header: the window buttons
    # (window-*.svg) are drawn by hand for the desktop app and stay.
    for old in OUT.glob("*.svg"):
        if old.read_text().startswith(HEAD):
            old.unlink()
    for name, body in sorted(PATHS.items()):
        (OUT / f"{name}.svg").write_text(HEAD + body.replace("currentColor", "black") + "</svg>\n")
    print(f"{len(PATHS)} icons in {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
