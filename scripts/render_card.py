"""Utilitarian black-background Quest Card PNG renderer for ChronoLoch.

Uses matplotlib mathtext (no TeXLive required) and prints JSON {"width", "height"}.
"""

from __future__ import annotations

import json
import sys
import textwrap
from pathlib import Path
from typing import Any

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Rectangle


BG_COLOR = "#000000"
BORDER_COLOR = "#666666"
TEXT_COLOR = "#e4e4e7"
MUTED_COLOR = "#9ca3af"
AMBER_COLOR = "#d4a72c"


def wrap_prompt(text: str, width: int = 86) -> list[str]:
    lines: list[str] = []
    for paragraph in text.splitlines() or [""]:
        wrapped = textwrap.wrap(paragraph.strip(), width=width) if paragraph.strip() else [""]
        lines.extend(wrapped)
    return lines


def sanitize_mathtext(expr: str) -> str:
    s = expr.strip()
    if s.startswith("$$") and s.endswith("$$") and len(s) >= 4:
        s = s[2:-2].strip()
    elif s.startswith("$") and s.endswith("$") and len(s) >= 2:
        s = s[1:-1].strip()
    s = s.replace("\\dfrac", "\\frac").replace("\\tfrac", "\\frac")
    s = s.replace("\\left", "").replace("\\right", "")
    return s


def render_card(payload: dict[str, Any]) -> dict[str, int]:
    room_label = str(payload.get("room_label", "ROOM 01/04"))
    kind = str(payload.get("kind", "WARMUP")).upper()
    title = str(payload.get("title", "Zadanie"))
    limit_str = str(payload.get("limit_str", "LIMIT 05:00"))
    reward_str = str(payload.get("reward_str", "REWARD 40 XP"))
    prompt_text = str(payload.get("prompt_text", ""))
    latex_lines = [str(x) for x in payload.get("latex_lines", []) if str(x).strip()]
    output_png = Path(str(payload["output_png"]))
    output_png.parent.mkdir(parents=True, exist_ok=True)

    wrapped = wrap_prompt(prompt_text, width=86)
    fig_w = 10.6
    line_count = max(1, len(wrapped))
    math_count = len(latex_lines)
    fig_h = max(2.1, 1.05 + line_count * 0.30 + math_count * 0.56)

    dpi = 160
    fig = plt.figure(figsize=(fig_w, fig_h), dpi=dpi, facecolor=BG_COLOR)
    ax = fig.add_axes([0.0, 0.0, 1.0, 1.0])
    ax.set_xlim(0.0, 1.0)
    ax.set_ylim(0.0, 1.0)
    ax.axis("off")
    ax.set_facecolor(BG_COLOR)

    # Sharp 1px utilitarian frame and header separator.
    ax.add_patch(
        Rectangle((0.008, 0.02), 0.984, 0.96, fill=False, edgecolor=BORDER_COLOR, linewidth=1.1)
    )
    header_y = 1.0 - (0.42 / fig_h)
    ax.plot([0.008, 0.992], [header_y, header_y], color=BORDER_COLOR, linewidth=0.9)

    meta = f"{room_label}  |  {kind}  |  {limit_str}  |  {reward_str}"
    ax.text(
        0.025,
        1.0 - (0.21 / fig_h),
        meta,
        color=AMBER_COLOR,
        fontsize=10.5,
        fontfamily="monospace",
        fontweight="bold",
        va="center",
        ha="left",
    )

    cursor_y = header_y - (0.24 / fig_h)
    ax.text(
        0.025,
        cursor_y,
        title,
        color=TEXT_COLOR,
        fontsize=12.5,
        fontfamily="DejaVu Sans",
        fontweight="bold",
        va="center",
        ha="left",
    )
    cursor_y -= 0.30 / fig_h

    for line in wrapped:
        if line:
            ax.text(
                0.025,
                cursor_y,
                line,
                color=TEXT_COLOR,
                fontsize=11.0,
                fontfamily="DejaVu Sans",
                va="center",
                ha="left",
            )
        cursor_y -= 0.28 / fig_h

    if latex_lines:
        cursor_y -= 0.08 / fig_h
    for raw_math in latex_lines:
        cleaned = sanitize_mathtext(raw_math)
        text_obj = None
        try:
            text_obj = ax.text(
                0.04,
                cursor_y,
                f"${cleaned}$",
                color=TEXT_COLOR,
                fontsize=14.0,
                va="center",
                ha="left",
            )
            fig.canvas.draw()
            _ = text_obj.get_window_extent()
        except Exception:
            if text_obj is not None:
                text_obj.remove()
            ax.text(
                0.04,
                cursor_y,
                raw_math,
                color=MUTED_COLOR,
                fontsize=11.5,
                fontfamily="monospace",
                va="center",
                ha="left",
            )
        cursor_y -= 0.52 / fig_h

    fig.savefig(output_png, dpi=dpi, facecolor=BG_COLOR, edgecolor="none")
    plt.close(fig)
    return {"width": int(round(fig_w * dpi)), "height": int(round(fig_h * dpi))}


def main() -> int:
    try:
        payload = json.load(sys.stdin)
        dims = render_card(payload)
    except Exception as exc:
        print(json.dumps({"ok": False, "error": str(exc)}))
        return 1
    print(json.dumps({"ok": True, **dims}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
