use std::fs;
use std::path::Path;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use reqwest::blocking::Client;
use serde::Deserialize;

use super::prompt_builder::extract_json_block;
use super::sympy_bridge;
use super::vision_judge::JudgeResult;

#[derive(Debug, Deserialize)]
struct OllamaVlmVerdict {
    #[serde(default)]
    extracted_answer: String,
    #[serde(default)]
    extracted_units: String,
    #[serde(default)]
    reasoning_ok: bool,
    #[serde(default)]
    feedback_pl: String,
    #[serde(default)]
    detected_mistake_tag: Option<String>,
}

pub struct OllamaJudgeRequest<'a> {
    pub ollama_url: &'a str,
    pub model: &'a str,
    pub png_path: &'a Path,
    pub prompt_markdown: &'a str,
    pub expected_expr: &'a str,
    pub expected_units: &'a str,
    pub solution_steps: &'a [String],
    pub hints_used: i64,
    pub elapsed_sec: i64,
    pub limit_sec: i64,
}

fn compute_grade(
    is_correct: bool,
    reasoning_ok: bool,
    hints_used: i64,
    elapsed_sec: i64,
    limit_sec: i64,
) -> String {
    if !is_correct {
        "FAIL".to_string()
    } else if reasoning_ok && hints_used == 0 && elapsed_sec <= limit_sec {
        "S".to_string()
    } else if hints_used == 0 {
        "A".to_string()
    } else if hints_used == 1 {
        "B".to_string()
    } else {
        "C".to_string()
    }
}

fn merge_with_sympy(
    verdict: OllamaVlmVerdict,
    model: &str,
    expected_expr: &str,
    expected_units: &str,
    hints_used: i64,
    elapsed_sec: i64,
    limit_sec: i64,
) -> JudgeResult {
    let ans = verdict.extracted_answer.trim();
    let unit = verdict.extracted_units.trim();
    let combined = if unit.is_empty() || ans.is_empty() {
        ans.to_string()
    } else {
        format!("{ans} {unit}")
    };

    if !ans.is_empty() && !expected_expr.trim().is_empty() {
        if let Ok(sym) = sympy_bridge::check_answer(&combined, expected_expr, expected_units) {
            if sym.ok {
                let is_correct = sym.is_correct;
                let grade = compute_grade(
                    is_correct,
                    verdict.reasoning_ok,
                    hints_used,
                    elapsed_sec,
                    limit_sec,
                );
                let mistake_tag = if is_correct {
                    None
                } else {
                    sym.mistake_tag.or(verdict.detected_mistake_tag)
                };
                let feedback = if verdict.feedback_pl.trim().is_empty() {
                    format!("Odczyt: {combined} | {}", sym.feedback)
                } else {
                    format!("Odczyt: {combined} | {} ({})", verdict.feedback_pl.trim(), sym.feedback)
                };
                return JudgeResult {
                    grade,
                    is_correct,
                    feedback,
                    mistake_tag,
                    source: format!("OLLAMA/{model}+SYMPY"),
                };
            }
        }
    }

    let is_correct = verdict.reasoning_ok && verdict.detected_mistake_tag.is_none();
    let grade = compute_grade(is_correct, verdict.reasoning_ok, hints_used, elapsed_sec, limit_sec);
    JudgeResult {
        grade,
        is_correct,
        feedback: if verdict.feedback_pl.trim().is_empty() {
            "Brak czytelnego wyniku koncowego na stronie.".to_string()
        } else {
            verdict.feedback_pl
        },
        mistake_tag: verdict.detected_mistake_tag,
        source: format!("OLLAMA/{model}"),
    }
}

fn parse_ollama_response(raw_json: &serde_json::Value) -> Result<OllamaVlmVerdict, String> {
    let content = raw_json["message"]["content"]
        .as_str()
        .ok_or_else(|| "Ollama response missing message.content".to_string())?;
    let block = extract_json_block(content)?;
    serde_json::from_str::<OllamaVlmVerdict>(&block)
        .map_err(|e| format!("invalid Ollama judge JSON: {e} ({block})"))
}

pub fn judge_tier2_ollama(req: &OllamaJudgeRequest<'_>) -> Result<JudgeResult, String> {
    let png_bytes = fs::read(req.png_path).map_err(|e| format!("failed reading page PNG: {e}"))?;
    let b64 = STANDARD.encode(png_bytes);

    let instruction = format!(
        "Odczytaj odreczne rozwiazanie ponizej ramki zadania (zignoruj sama ramke Quest Card u gory).\n\
         Tresc zadania: {}\n\
         Kroki wzorcowe (pomocniczo): {}\n\
         Zwroc wylacznie czysty JSON (zero komentarzy):\n\
         {{\"extracted_answer\":\"sam wynik w skladni SymPy np. 10, x**2/2, -cos(x), albo '' jesli brak\",\
         \"extracted_units\":\"jednostka SI np. m/s^2 albo ''\",\
         \"reasoning_ok\":true/false,\
         \"feedback_pl\":\"1 zwiezle zdanie po polsku o toku rozwiazania\",\
         \"detected_mistake_tag\":null|\"sign_error\"|\"missing_units\"|\"algebra_slip\"|\"concept_error\"}}",
        req.prompt_markdown,
        req.solution_steps.join(" | ")
    );

    let url = format!("{}/api/chat", req.ollama_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": req.model,
        "stream": false,
        "think": false,
        "keep_alive": "15m",
        "options": {
            "num_ctx": 3072,
            "num_gpu": 99,
            "temperature": 0.1
        },
        "messages": [{
            "role": "user",
            "content": instruction,
            "images": [b64]
        }]
    });

    let client = Client::builder()
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .map_err(|e| format!("Ollama request failed ({url}): {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("Ollama HTTP {status}: {text}"));
    }

    let raw_json: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let verdict = parse_ollama_response(&raw_json)?;
    Ok(merge_with_sympy(
        verdict,
        req.model,
        req.expected_expr,
        req.expected_units,
        req.hints_used,
        req.elapsed_sec,
        req.limit_sec,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ollama_chat_json_response() {
        let val = serde_json::json!({
            "message": {
                "content": "```json\n{\"extracted_answer\":\"10\",\"extracted_units\":\"\",\"reasoning_ok\":true,\"feedback_pl\":\"Dobry tok\",\"detected_mistake_tag\":null}\n```"
            }
        });
        let v = parse_ollama_response(&val).unwrap();
        assert_eq!(v.extracted_answer, "10");
        assert!(v.reasoning_ok);
        assert!(v.detected_mistake_tag.is_none());
    }

    #[test]
    fn fallback_verdict_marks_mistake_as_fail() {
        let v = OllamaVlmVerdict {
            extracted_answer: String::new(),
            extracted_units: String::new(),
            reasoning_ok: false,
            feedback_pl: "Bledny znak".into(),
            detected_mistake_tag: Some("sign_error".into()),
        };
        let res = merge_with_sympy(v, "qwen3.5:9b", "10", "", 0, 60, 180);
        assert!(!res.is_correct);
        assert_eq!(res.grade, "FAIL");
        assert_eq!(res.mistake_tag.as_deref(), Some("sign_error"));
    }
}
