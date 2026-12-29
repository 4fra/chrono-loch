"""Utilitarian black-background Quest Card PNG renderer for ChronoLoch.

Uses matplotlib mathtext (no TeXLive required) and prints JSON {"width", "height"}.
"""

from __future__ import annotations

import json
import re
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

_INLINE_MATH_RE = re.compile(r"\\\((.+?)\\\)|\\\[(.+?)\\\]", re.DOTALL)
_DOLLAR_SPAN_RE = re.compile(r"\$([^$]+)\$")


def sanitize_mathtext(expr: str) -> str:
    s = expr.strip()
    if s.startswith("$$") and s.endswith("$$") and len(s) >= 4:
        s = s[2:-2].strip()
    elif s.startswith("$") and s.endswith("$") and len(s) >= 2:
        s = s[1:-1].strip()
    elif s.startswith(r"\(") and s.endswith(r"\)") and len(s) >= 4:
        s = s[2:-2].strip()
    elif s.startswith(r"\[") and s.endswith(r"\]") and len(s) >= 4:
        s = s[2:-2].strip()
    s = s.replace("\\dfrac", "\\frac").replace("\\tfrac", "\\frac")
    s = s.replace("\\left", "").replace("\\right", "")
    return s


def _canonical_math(raw: str) -> str:
    s = sanitize_mathtext(raw)
    return re.sub(r"\s+", "", s).replace("$", "")


def normalize_inline_math(text: str) -> str:
    def repl(match: re.Match[str]) -> str:
        inner = match.group(1) if match.group(1) is not None else match.group(2)
        return f"${sanitize_mathtext(inner)}$"

    converted = _INLINE_MATH_RE.sub(repl, text)
    return _DOLLAR_SPAN_RE.sub(lambda m: f"${sanitize_mathtext(m.group(1))}$", converted)


def dedupe_prompt_vs_latex(prompt_text: str, latex_lines: list[str]) -> str:
    latex_keys = {_canonical_math(x) for x in latex_lines if _canonical_math(x)}
    if not latex_keys:
        return prompt_text
    kept: list[str] = []
    for line in prompt_text.splitlines():
        stripped = line.strip()
        if stripped and _canonical_math(stripped) in latex_keys:
            continue
        kept.append(line)
    # Collapse excess consecutive blank lines left after removing duplicate formulas.
    text = "\n".join(kept)
    return re.sub(r"\n{3,}", "\n\n", text).strip()


def wrap_prompt(text: str, width: int = 86) -> list[str]:
    lines: list[str] = []
    for paragraph in text.splitlines() or [""]:
        raw = paragraph.strip()
        if not raw:
            if lines and lines[-1] != "":
                lines.append("")
            continue
        # Protect spaces inside $...$ so wrapping never splits a mathtext span across lines.
        protected = _DOLLAR_SPAN_RE.sub(lambda m: m.group(0).replace(" ", "\u0000"), raw)
        wrapped = textwrap.wrap(protected, width=width, break_long_words=False)
        lines.extend(line.replace("\u0000", " ") for line in wrapped)
    while lines and lines[-1] == "":
        lines.pop()
    return lines


def _draw_safe_line(
    fig: Any, ax: Any, x: float, y: float, text: str, fontsize: float, color: str, fontfamily: str
) -> None:
    text_obj = None
    try:
        text_obj = ax.text(
            x, y, text, color=color, fontsize=fontsize, fontfamily=fontfamily, va="center", ha="left"
        )
        fig.canvas.draw()
        _ = text_obj.get_window_extent()
    except Exception:
        if text_obj is not None:
            text_obj.remove()
        plain = text.replace("$", "")
        ax.text(
            x, y, plain, color=MUTED_COLOR, fontsize=fontsize - 0.5,
            fontfamily="monospace", va="center", ha="left",
        )


def render_card(payload: dict[str, Any]) -> dict[str, int]:
    room_label = str(payload.get("room_label", "ROOM 01/04"))
    kind = str(payload.get("kind", "WARMUP")).upper()
    title = str(payload.get("title", "Zadanie"))
    limit_str = str(payload.get("limit_str", "LIMIT 05:00"))
    reward_str = str(payload.get("reward_str", "REWARD 40 XP"))
    latex_lines = [str(x) for x in payload.get("latex_lines", []) if str(x).strip()]
    prompt_text = dedupe_prompt_vs_latex(str(payload.get("prompt_text", "")), latex_lines)
    prompt_text = normalize_inline_math(prompt_text)
    output_png = Path(str(payload["output_png"]))
    output_png.parent.mkdir(parents=True, exist_ok=True)

    wrapped = wrap_prompt(prompt_text, width=84)
    fig_w = 10.6
    line_count = max(1, len(wrapped))
    math_count = len(latex_lines)
    fig_h = max(2.1, 1.05 + line_count * 0.34 + math_count * 0.58)

    dpi = 160
    fig = plt.figure(figsize=(fig_w, fig_h), dpi=dpi, facecolor=BG_COLOR)
    ax = fig.add_axes([0.0, 0.0, 1.0, 1.0])
    ax.set_xlim(0.0, 1.0)
    ax.set_ylim(0.0, 1.0)
    ax.axis("off")
    ax.set_facecolor(BG_COLOR)

    ax.add_patch(
        Rectangle((0.008, 0.02), 0.984, 0.96, fill=False, edgecolor=BORDER_COLOR, linewidth=1.1)
    )
    header_y = 1.0 - (0.42 / fig_h)
    ax.plot([0.008, 0.992], [header_y, header_y], color=BORDER_COLOR, linewidth=0.9)

    meta = f"{room_label}  |  {kind}  |  {limit_str}  |  {reward_str}"
    ax.text(
        0.025, 1.0 - (0.21 / fig_h), meta, color=AMBER_COLOR,
        fontsize=10.5, fontfamily="monospace", fontweight="bold", va="center", ha="left",
    )

    cursor_y = header_y - (0.24 / fig_h)
    ax.text(
        0.025, cursor_y, title, color=TEXT_COLOR,
        fontsize=12.5, fontfamily="DejaVu Sans", fontweight="bold", va="center", ha="left",
    )
    cursor_y -= 0.32 / fig_h

    for line in wrapped:
        if line:
            _draw_safe_line(fig, ax, 0.025, cursor_y, line, 11.2, TEXT_COLOR, "DejaVu Sans")
        cursor_y -= 0.32 / fig_h

    if latex_lines:
        cursor_y -= 0.10 / fig_h
    for raw_math in latex_lines:
        cleaned = sanitize_mathtext(raw_math)
        _draw_safe_line(fig, ax, 0.04, cursor_y, f"${cleaned}$", 14.5, TEXT_COLOR, "DejaVu Sans")
        cursor_y -= 0.54 / fig_h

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
