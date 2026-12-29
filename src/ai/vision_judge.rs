use std::fs;
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use super::prompt_builder::extract_json_block;
use super::sympy_bridge;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JudgeResult {
    pub grade: String,
    pub is_correct: bool,
    pub feedback: String,
    pub mistake_tag: Option<String>,
    pub source: String,
}

#[derive(Debug, Deserialize)]
struct GeminiVisionJson {
    #[serde(default = "default_true")]
    has_handwriting: bool,
    grade: String,
    is_correct: bool,
    #[serde(alias = "feedback_pl")]
    feedback: String,
    detected_mistake_tag: Option<String>,
}

fn default_true() -> bool {
    true
}

pub fn judge_tier1_sympy(
    user_answer: &str,
    expected_expr: &str,
    expected_units: &str,
    hints_used: i64,
    elapsed_sec: i64,
    limit_sec: i64,
) -> Result<JudgeResult, String> {
    let res = sympy_bridge::check_answer(user_answer, expected_expr, expected_units)?;
    if !res.ok {
        return Err(res
            .error
            .unwrap_or_else(|| "SymPy verifier returned ok=false".to_string()));
    }
    let grade = if !res.is_correct {
        "FAIL".to_string()
    } else if hints_used == 0 && elapsed_sec <= limit_sec {
        "S".to_string()
    } else if hints_used == 0 {
        "A".to_string()
    } else if hints_used == 1 {
        "B".to_string()
    } else {
        "C".to_string()
    };

    Ok(JudgeResult {
        grade,
        is_correct: res.is_correct,
        feedback: res.feedback,
        mistake_tag: res.mistake_tag,
        source: "SYMPY".to_string(),
    })
}

pub fn judge_tier2_gemini(
    api_key: &str,
    png_path: &Path,
    prompt_markdown: &str,
    expected_expr: &str,
    solution_steps: &[String],
) -> Result<JudgeResult, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Missing Gemini API key in CFG.".to_string());
    }
    let png_bytes = fs::read(png_path).map_err(|e| format!("failed reading page PNG: {e}"))?;
    let b64 = STANDARD.encode(png_bytes);

    let instruction = format!(
        "This image contains ONLY the student's handwriting on a black grid.\n\
         If the page is blank or lacks a written solution, return has_handwriting=false, is_correct=false, grade=\"FAIL\".\n\
         Problem statement: {prompt_markdown}\n\
         Expected symbolic result: {expected_expr}\n\
         Reference steps: {}\n\
         Return ONLY pure JSON:\n\
         {{\"has_handwriting\":true/false,\"grade\":\"S|A|B|C|FAIL\",\"is_correct\":true/false,\"feedback\":\"concise English feedback\",\"detected_mistake_tag\":null|\"sign_error\"|\"missing_units\"|\"algebra_slip\"|\"concept_error\"}}",
        solution_steps.join(" | ")
    );

    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key={key}"
    );
    let body = serde_json::json!({
        "contents": [{
            "parts": [
                { "text": instruction },
                { "inline_data": { "mime_type": "image/png", "data": b64 } }
            ]
        }]
    });

    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .map_err(|e| format!("Gemini request failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("Gemini HTTP {status}: {text}"));
    }

    let json: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    let text = json["candidates"][0]["content"]["parts"][0]["text"]
        .as_str()
        .ok_or_else(|| "Gemini response missing text candidate".to_string())?;
    let block = extract_json_block(text)?;
    let parsed: GeminiVisionJson =
        serde_json::from_str(&block).map_err(|e| format!("invalid Gemini judge JSON: {e}"))?;

    if !parsed.has_handwriting {
        return Ok(JudgeResult {
            grade: "FAIL".to_string(),
            is_correct: false,
            feedback: "No handwritten solution detected on page.".to_string(),
            mistake_tag: None,
            source: "GEMINI_VISION".to_string(),
        });
    }

    Ok(JudgeResult {
        grade: parsed.grade.to_uppercase(),
        is_correct: parsed.is_correct,
        feedback: parsed.feedback,
        mistake_tag: parsed.detected_mistake_tag,
        source: "GEMINI_VISION".to_string(),
    })
}
