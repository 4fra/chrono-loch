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

pub fn build_run_prompt(
    subject_name: &str,
    floor: i64,
    has_due_nemesis: bool,
    adaptive_note: &str,
) -> String {
    let miniboss_note = if has_due_nemesis {
        "Generate miniboss as a simple fallback problem."
    } else {
        "Generate miniboss as a challenging lecture synthesis problem (~8 minutes)."
    };
    let adapt_block = if adaptive_note.trim().is_empty() {
        String::new()
    } else {
        format!("\nAdaptive student progress context:\n{}\n", adaptive_note.trim())
    };

    format!(
        r#"You are a problem generator for "{subject_name}" (Floor {floor}) grounded strictly in the selected recent lecture and exercise sources.
Generate a short roguelike dungeon set as pure JSON (no prose, no comments outside the JSON object).
Write all problem text, hints, and solution steps in clear English.
{miniboss_note}{adapt_block}

Requirements for every task:
- "sympy_expr": a single SymPy-parseable mathematical expression or number (use *, **, sqrt, sin, cos, exp, log, pi; no units, no '=').
- "expected_units": short SI unit string for physics (e.g. "m/s^2", "N", "J"), or "" for math.
- "latex_display": clean LaTeX formula (no $$, no matrix environment). Do NOT repeat this formula inside "prompt_markdown".
- "prompt_markdown": concise English prompt; use $...$ for any inline variables or short math instead of \(...\).
- "hints": exactly 3 progressive hints from weakest to strongest (never reveal the final answer).
- "solution_steps": 3-5 concise solution steps.

Return exactly this JSON structure:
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

pub fn build_spark_prompt(subject_name: &str, adaptive_note: &str) -> String {
    let adapt = if adaptive_note.trim().is_empty() {
        String::new()
    } else {
        format!("\nFocus hint: {}\n", adaptive_note.trim())
    };
    format!(
        r#"Generate ONE ultra-fast 60-second warmup spark problem for "{subject_name}" strictly from the selected sources.
It should be approachable and solvable mentally or in 2 lines to build momentum.{adapt}
Write all text in English. Return ONLY pure JSON:
{{
  "kind": "spark",
  "title": "...",
  "prompt_markdown": "...",
  "latex_display": "...",
  "sympy_expr": "...",
  "expected_units": "",
  "hints": ["...", "..."],
  "solution_steps": ["...", "..."],
  "time_limit_sec": 60
}}"#
    )
}

pub fn build_disarm_prompt(subject_name: &str) -> String {
    format!(
        r#"Generate ONE short 3-minute chest-disarm problem for "{subject_name}" strictly from the selected sources.
Write all text in English. Return ONLY pure JSON:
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
        "spark" => RoomKind::Spark,
        "drill" => RoomKind::Drill,
        "exam" => RoomKind::Exam,
        _ => RoomKind::Warmup,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_from_markdown_fence() {
        let raw = "Tasks:\n```json\n{\"kind\":\"disarm\",\"title\":\"T\",\"prompt_markdown\":\"P\",\"latex_display\":\"x\",\"sympy_expr\":\"2\"}\n```\nDone!";
        let block = extract_json_block(raw).unwrap();
        let parsed: GeneratedTask = serde_json::from_str(&block).unwrap();
        assert_eq!(parsed.kind, "disarm");
        assert_eq!(parsed.sympy_expr, "2");
        assert_eq!(parsed.time_limit_sec, 300);
    }

    #[test]
    fn extracts_json_from_surrounding_prose() {
        let raw = "Result: {\"a\": 1, \"b\": {\"c\": 2}} end.";
        assert_eq!(
            extract_json_block(raw).unwrap(),
            "{\"a\": 1, \"b\": {\"c\": 2}}"
        );
    }
}
