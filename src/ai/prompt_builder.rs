use serde::{Deserialize, Serialize};

use crate::db::models::RoomKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedTask {
    pub kind: String,
    pub title: String,
    pub prompt_markdown: String,
    pub latex_display: String,
    pub sympy_expr: String,
    #[serde(default)]
    pub expected_units: String,
    #[serde(default)]
    pub hints: Vec<String>,
    #[serde(default)]
    pub solution_steps: Vec<String>,
    #[serde(default = "default_limit")]
    pub time_limit_sec: i64,
}

fn default_limit() -> i64 {
    300
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratedRunPayload {
    pub warmup: GeneratedTask,
    pub crossroads: Vec<GeneratedTask>,
    pub miniboss: GeneratedTask,
    pub boss: GeneratedTask,
}

pub fn build_run_prompt(subject_name: &str, floor: i64, has_due_nemesis: bool) -> String {
    let miniboss_note = if has_due_nemesis {
        "Pole miniboss wygeneruj awaryjnie jako proste zadanie rezerwowe."
    } else {
        "Pole miniboss ma byc wymagajacym zadaniem z wykladu (ok. 8 minut)."
    };

    format!(
        r#"Jestes generatorem zadan z przedmiotu "{subject_name}" (Pietro {floor}) opartym wylacznie na wybranych zrodlach z ostatnich wykladow i cwiczen.
Wygeneruj krotki zestaw roguelike w czystym JSON (bez komentarzy, bez dodatkowego tekstu poza blokiem JSON).
Jezyk tresci, podpowiedzi i krokow: polski.
{miniboss_note}

Wymagania dla kazdego zadania:
- "sympy_expr": pojedyncze wyrazenie matematyczne lub liczba parsowalna przez SymPy (uzyj *, **, sqrt, sin, cos, exp, log, pi; bez jednostek i bez znaku '=').
- "expected_units": dla fizyki krotka jednostka SI (np. "m/s^2", "N", "J"), dla matematyki "".
- "latex_display": czytelny wzor LaTeX (bez $$, bez environment matrix). NIE powtarzaj tego samego wzoru wewnatrz "prompt_markdown".
- "prompt_markdown": krotki tekst po polsku; jesli uzywasz pojedynczych zmiennych lub wzorow inline, zapisz je jako $...$ zamiast \(...\).
- "hints": dokladnie 3 krotkie wskazowki od najslabszej do najmocniejszej (bez podawania gotowego wyniku).
- "solution_steps": 3-5 zwiezlych krokow rozwiazania.

Zwroc dokladnie taka strukture JSON:
{{
  "warmup": {{
    "kind": "warmup",
    "title": "...",
    "prompt_markdown": "...",
    "latex_display": "...",
    "sympy_expr": "...",
    "expected_units": "",
    "hints": ["...", "...", "..."],
    "solution_steps": ["...", "..."],
    "time_limit_sec": 180
  }},
  "crossroads": [
    {{ "kind": "sprint", "title": "...", "prompt_markdown": "...", "latex_display": "...", "sympy_expr": "...", "expected_units": "", "hints": ["..."], "solution_steps": ["..."], "time_limit_sec": 240 }},
    {{ "kind": "altar", "title": "...", "prompt_markdown": "...", "latex_display": "...", "sympy_expr": "...", "expected_units": "", "hints": ["..."], "solution_steps": ["..."], "time_limit_sec": 420 }},
    {{ "kind": "mystery", "title": "...", "prompt_markdown": "...", "latex_display": "...", "sympy_expr": "...", "expected_units": "", "hints": ["..."], "solution_steps": ["..."], "time_limit_sec": 300 }}
  ],
  "miniboss": {{ "kind": "miniboss", "title": "...", "prompt_markdown": "...", "latex_display": "...", "sympy_expr": "...", "expected_units": "", "hints": ["..."], "solution_steps": ["..."], "time_limit_sec": 480 }},
  "boss": {{ "kind": "boss", "title": "...", "prompt_markdown": "...", "latex_display": "...", "sympy_expr": "...", "expected_units": "", "hints": ["..."], "solution_steps": ["..."], "time_limit_sec": 780 }}
}}"#
    )
}

pub fn build_disarm_prompt(subject_name: &str) -> String {
    format!(
        r#"Wygeneruj JEDNO krotkie 3-minutowe zadanie rozbrajajace skrzynie z przedmiotu "{subject_name}" na podstawie wybranych zrodel.
Zwroc wylacznie czysty JSON:
{{
  "kind": "disarm",
  "title": "...",
  "prompt_markdown": "...",
  "latex_display": "...",
  "sympy_expr": "...",
  "expected_units": "",
  "hints": ["...", "...", "..."],
  "solution_steps": ["...", "..."],
  "time_limit_sec": 180
}}"#
    )
}

pub fn extract_json_block(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Ok(trimmed.to_string());
    }
    if let Some(start) = trimmed.find("```json") {
        let rest = &trimmed[start + 7..];
        if let Some(end) = rest.find("```") {
            return Ok(rest[..end].trim().to_string());
        }
    }
    if let Some(start) = trimmed.find("```") {
        let rest = &trimmed[start + 3..];
        if let Some(end) = rest.find("```") {
            let inner = rest[..end].trim();
            if inner.starts_with('{') {
                return Ok(inner.to_string());
            }
        }
    }
    if let (Some(first), Some(last)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if last > first {
            return Ok(trimmed[first..=last].to_string());
        }
    }
    Err("no JSON object found in NotebookLM response".to_string())
}

pub fn parse_kind(raw: &str) -> RoomKind {
    match raw.to_lowercase().as_str() {
        "sprint" => RoomKind::Sprint,
        "altar" => RoomKind::Altar,
        "mystery" => RoomKind::Mystery,
        "miniboss" => RoomKind::Miniboss,
        "boss" => RoomKind::Boss,
        "disarm" => RoomKind::Disarm,
        _ => RoomKind::Warmup,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_from_markdown_fence() {
        let raw = "Oto zadania:\n```json\n{\"kind\":\"disarm\",\"title\":\"T\",\"prompt_markdown\":\"P\",\"latex_display\":\"x\",\"sympy_expr\":\"2\"}\n```\nPowodzenia!";
        let block = extract_json_block(raw).unwrap();
        let parsed: GeneratedTask = serde_json::from_str(&block).unwrap();
        assert_eq!(parsed.kind, "disarm");
        assert_eq!(parsed.sympy_expr, "2");
        assert_eq!(parsed.time_limit_sec, 300);
    }

    #[test]
    fn extracts_json_from_surrounding_prose() {
        let raw = "Wynik: {\"a\": 1, \"b\": {\"c\": 2}} koniec.";
        assert_eq!(
            extract_json_block(raw).unwrap(),
            "{\"a\": 1, \"b\": {\"c\": 2}}"
        );
    }
}
