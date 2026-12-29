"""SymPy math verification and SI unit checker for ChronoLoch.

Reads a JSON payload from stdin and prints a JSON result to stdout.
Actions:
  - "validate": check that an expression parses cleanly in SymPy.
  - "check": compare user answer against expected expression with unit check.
"""

from __future__ import annotations

import json
import re
import sys
from typing import Any

import sympy as sp
from sympy.parsing.sympy_parser import (
    convert_xor,
    implicit_multiplication_application,
    parse_expr,
    standard_transformations,
)

TRANSFORMATIONS = standard_transformations + (implicit_multiplication_application, convert_xor)

SAFE_LOCALS: dict[str, Any] = {
    "pi": sp.pi, "e": sp.E, "E": sp.E, "I": sp.I, "oo": sp.oo,
    "sqrt": sp.sqrt, "sin": sp.sin, "cos": sp.cos, "tan": sp.tan, "tg": sp.tan,
    "cot": sp.cot, "ctg": sp.cot, "asin": sp.asin, "acos": sp.acos, "atan": sp.atan,
    "sinh": sp.sinh, "cosh": sp.cosh, "tanh": sp.tanh,
    "ln": sp.log, "log": sp.log, "exp": sp.exp, "abs": sp.Abs,
}

# Canonical SI base exponents: (kg, m, s, A, K, mol)
SI_UNITS: dict[str, tuple[int, int, int, int, int, int]] = {
    "1": (0, 0, 0, 0, 0, 0), "kg": (1, 0, 0, 0, 0, 0), "m": (0, 1, 0, 0, 0, 0),
    "s": (0, 0, 1, 0, 0, 0), "a": (0, 0, 0, 1, 0, 0), "k": (0, 0, 0, 0, 1, 0),
    "mol": (0, 0, 0, 0, 0, 1), "n": (1, 1, -2, 0, 0, 0), "j": (1, 2, -2, 0, 0, 0),
    "w": (1, 2, -3, 0, 0, 0), "pa": (1, -1, -2, 0, 0, 0), "hz": (0, 0, -1, 0, 0, 0),
    "rad": (0, 0, 0, 0, 0, 0),
}


def normalize_expr_str(raw: str) -> str:
    s = raw.strip()
    s = s.replace("−", "-").replace("×", "*").replace("·", "*").replace(",", ".")
    s = re.sub(r"\\left|\\right|\$", "", s)
    return s.strip()


def parse_math(raw: str) -> sp.Expr:
    cleaned = normalize_expr_str(raw)
    if not cleaned:
        raise ValueError("empty expression")
    return parse_expr(cleaned, local_dict=SAFE_LOCALS, transformations=TRANSFORMATIONS)


def unit_dimensions(raw: str) -> tuple[int, ...] | None:
    s = raw.strip().replace("^", "**").replace("·", "*").replace(" ", "")
    if not s:
        return (0, 0, 0, 0, 0, 0)
    dims = [0, 0, 0, 0, 0, 0]
    sign = 1
    # Temporarily protect '**' exponent operator before splitting on '*' and '/'.
    tokens = re.split(r"([*/])", s.replace("**", "__POW__"))
    for tok in tokens:
        if not tok:
            continue
        if tok == "*":
            sign = 1
            continue
        if tok == "/":
            sign = -1
            continue
        tok = tok.replace("__POW__", "**")
        m = re.fullmatch(r"([A-Za-z]+)(?:\*\*(-?\d+))?", tok)
        if not m:
            return None
        name = m.group(1).lower()
        power = int(m.group(2)) if m.group(2) else 1
        vec = SI_UNITS.get(name)
        if vec is None:
            return None
        for i in range(6):
            dims[i] += sign * power * vec[i]
    return tuple(dims)


def split_value_and_unit(raw: str, expect_unit: str) -> tuple[str, str]:
    s = normalize_expr_str(raw)
    if not expect_unit:
        return s, ""
    m = re.match(r"^(.+?)\s+([A-Za-z][A-Za-z0-9*/^.-]*)$", s)
    if m and unit_dimensions(m.group(2)) is not None:
        return m.group(1).strip(), m.group(2).strip()
    return s, ""


def handle_validate(payload: dict[str, Any]) -> dict[str, Any]:
    raw = str(payload.get("expr", ""))
    try:
        parsed = parse_math(raw)
        simplified = str(sp.simplify(parsed))
        return {"ok": True, "valid": True, "simplified": simplified}
    except Exception as exc:
        return {"ok": True, "valid": False, "error": str(exc)}


def handle_check(payload: dict[str, Any]) -> dict[str, Any]:
    user_raw = str(payload.get("user", ""))
    expected_raw = str(payload.get("expected", ""))
    expected_units = str(payload.get("expected_units", "")).strip()
    tol = float(payload.get("tolerance", 1e-3))

    user_val_str, user_unit_str = split_value_and_unit(user_raw, expected_units)
    try:
        user_expr = parse_math(user_val_str)
        expected_expr = parse_math(expected_raw)
    except Exception as exc:
        return {
            "ok": True,
            "is_correct": False,
            "mistake_tag": "syntax_error",
            "feedback": f"Blad parsowania wyrazenia: {exc}",
        }

    unit_ok = True
    if expected_units:
        exp_dim = unit_dimensions(expected_units)
        usr_dim = unit_dimensions(user_unit_str) if user_unit_str else None
        if user_unit_str and exp_dim is not None and usr_dim is not None:
            unit_ok = exp_dim == usr_dim
        elif not user_unit_str:
            unit_ok = False

    diff_zero = False
    sign_flipped = False
    try:
        diff = sp.simplify(user_expr - expected_expr)
        diff_zero = diff == 0
        if not diff_zero:
            if sp.simplify(user_expr + expected_expr) == 0:
                sign_flipped = True
            elif user_expr.free_symbols == set() and expected_expr.free_symbols == set():
                uv = complex(user_expr.evalf())
                ev = complex(expected_expr.evalf())
                if abs(uv - ev) <= tol * max(1.0, abs(ev)):
                    diff_zero = True
                elif abs(uv + ev) <= tol * max(1.0, abs(ev)):
                    sign_flipped = True
    except Exception as exc:
        return {
            "ok": True,
            "is_correct": False,
            "mistake_tag": "eval_error",
            "feedback": f"Nie udalo sie porownac wyrazen: {exc}",
        }

    if diff_zero and unit_ok:
        return {
            "ok": True,
            "is_correct": True,
            "mistake_tag": None,
            "feedback": "OK: wynik zgodny symbolicznie/numerycznie.",
        }
    if diff_zero and not unit_ok:
        tag = "missing_units" if not user_unit_str else "wrong_units"
        msg = (
            f"Wartosc poprawna, ale brakuje jednostki ({expected_units})."
            if not user_unit_str
            else f"Wartosc poprawna, ale bledna jednostka '{user_unit_str}' (oczekiwano {expected_units})."
        )
        return {"ok": True, "is_correct": False, "mistake_tag": tag, "feedback": msg}
    if sign_flipped:
        return {
            "ok": True,
            "is_correct": False,
            "mistake_tag": "sign_error",
            "feedback": "Bledny znak: wynik ma przeciwny znak do oczekiwanego.",
        }
    return {
        "ok": True,
        "is_correct": False,
        "mistake_tag": "value_mismatch",
        "feedback": "Wynik niezgodny z wartoscia oczekiwana.",
    }


def main() -> int:
    try:
        payload = json.load(sys.stdin)
    except Exception as exc:
        print(json.dumps({"ok": False, "error": f"invalid json: {exc}"}))
        return 1
    action = payload.get("action")
    if action == "validate":
        result = handle_validate(payload)
    elif action == "check":
        result = handle_check(payload)
    else:
        result = {"ok": False, "error": f"unknown action: {action}"}
    print(json.dumps(result, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
