"""Pytest suite for verify_math.py and render_card.py."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

SCRIPTS_DIR = Path(__file__).parent


def run_script(name: str, payload: dict) -> dict:
    proc = subprocess.run(
        [sys.executable, str(SCRIPTS_DIR / name)],
        input=json.dumps(payload),
        text=True,
        capture_output=True,
        check=True,
    )
    return json.loads(proc.stdout)


def test_validate_valid_and_invalid() -> None:
    ok = run_script("verify_math.py", {"action": "validate", "expr": "(1/2)*x^2 + sin(x)"})
    assert ok["ok"] is True
    assert ok["valid"] is True

    bad = run_script("verify_math.py", {"action": "validate", "expr": "((1+"})
    assert bad["ok"] is True
    assert bad["valid"] is False


def test_check_symbolic_equivalence() -> None:
    res = run_script(
        "verify_math.py",
        {"action": "check", "user": "x^2/2", "expected": "(1/2)*x**2"},
    )
    assert res["is_correct"] is True
    assert res["mistake_tag"] is None


def test_check_trig_identity_and_implicit_mul() -> None:
    res = run_script(
        "verify_math.py",
        {"action": "check", "user": "1", "expected": "sin(x)^2 + cos(x)^2"},
    )
    assert res["is_correct"] is True

    res2 = run_script(
        "verify_math.py",
        {"action": "check", "user": "2x + 3", "expected": "2*x + 3"},
    )
    assert res2["is_correct"] is True


def test_check_sign_error() -> None:
    res = run_script(
        "verify_math.py",
        {"action": "check", "user": "-cos(x)", "expected": "cos(x)"},
    )
    assert res["is_correct"] is False
    assert res["mistake_tag"] == "sign_error"


def test_check_physics_units() -> None:
    ok = run_script(
        "verify_math.py",
        {
            "action": "check",
            "user": "9.81 m*s^-2",
            "expected": "9.81",
            "expected_units": "m/s^2",
        },
    )
    assert ok["is_correct"] is True

    missing = run_script(
        "verify_math.py",
        {
            "action": "check",
            "user": "9.81",
            "expected": "9.81",
            "expected_units": "m/s^2",
        },
    )
    assert missing["is_correct"] is False
    assert missing["mistake_tag"] == "missing_units"

    wrong = run_script(
        "verify_math.py",
        {
            "action": "check",
            "user": "9.81 m/s",
            "expected": "9.81",
            "expected_units": "m/s^2",
        },
    )
    assert wrong["is_correct"] is False
    assert wrong["mistake_tag"] == "wrong_units"


def test_render_card_png_and_fallback(tmp_path: Path) -> None:
    out = tmp_path / "card.png"
    res = run_script(
        "render_card.py",
        {
            "room_label": "ROOM 01/04",
            "kind": "WARMUP",
            "title": "Oblicz pochodna funkcji zlozonej",
            "limit_str": "LIMIT 03:00",
            "reward_str": "REWARD 40 XP",
            "prompt_text": "Wyznacz pierwsza pochodna funkcji i uprosc wynik. Sprawdz dziedzine.",
            "latex_lines": [r"f(x) = \frac{1}{2} x^2 + \sin(x)", r"\begin{matrix}a&b\end{matrix}"],
            "output_png": str(out),
        },
    )
    assert res["ok"] is True
    assert res["width"] > 1000
    assert res["height"] > 200
    assert out.exists()
    assert out.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"


def test_render_card_inline_latex_and_dedupe(tmp_path: Path) -> None:
    out1 = tmp_path / "room1.png"
    res1 = run_script(
        "render_card.py",
        {
            "room_label": "ROOM 01/04",
            "kind": "WARMUP",
            "title": "Rozgrzewka: Granica z funkcjami trygonometrycznymi",
            "limit_str": "LIMIT 03:00",
            "reward_str": "REWARD 40 XP",
            "prompt_text": "Oblicz granicę funkcji:\n\\(\\lim_{x \\to 0} \\frac{\\sin 7x + \\sin 3x}{\\sin 5x - \\sin 4x}\\)",
            "latex_lines": [r"\lim_{x \to 0} \frac{\sin 7x + \sin 3x}{\sin 5x - \sin 4x}"],
            "output_png": str(out1),
        },
    )
    assert res1["ok"] is True
    assert out1.exists() and out1.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"

    out3 = tmp_path / "room3.png"
    res3 = run_script(
        "render_card.py",
        {
            "room_label": "ROOM 03/04",
            "kind": "MINIBOSS",
            "title": "Miniboss: Asymptota ukośna prawostronna",
            "limit_str": "LIMIT 08:00",
            "reward_str": "REWARD 85 XP",
            "prompt_text": "Wyznacz wyraz wolny \\(b\\) asymptoty ukośnej prawostronnej (\\(y = ax + b\\)) wykresu funkcji:\n\n\\(f(x) = \\sqrt{x^2 - 2x + 3} + x\\)\n\nprzy \\(x \\to +\\infty\\).",
            "latex_lines": [r"b = \lim_{x \to +\infty} (\sqrt{x^2 - 2x + 3} + x - ax)"],
            "output_png": str(out3),
        },
    )
    assert res3["ok"] is True
    assert out3.exists() and out3.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"

