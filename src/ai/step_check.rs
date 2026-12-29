use std::fs;
use std::path::Path;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use reqwest::blocking::Client;
use serde::Deserialize;

use super::prompt_builder::extract_json_block;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct StepCheckResult {
    #[serde(default)]
    pub ok_so_far: bool,
    #[serde(default)]
    pub line_ref: String,
    #[serde(default)]
    pub diagnosis: String,
}

fn parse_step_check_response(raw_json: &serde_json::Value) -> Result<StepCheckResult, String> {
    let content = raw_json["message"]["content"]
        .as_str()
        .ok_or_else(|| "Ollama step-check response missing message.content".to_string())?;
    let block = extract_json_block(content)?;
    serde_json::from_str::<StepCheckResult>(&block)
        .map_err(|e| format!("invalid step-check JSON: {e} ({block})"))
}

/// Mid-solve derivation check via local Ollama Vision.
/// Deliberately receives ONLY the handwriting PNG, prompt text, and problem formula —
/// never `sympy_expr` or `solution_steps` — so it cannot leak the final answer.
pub fn check_steps_ollama(
    ollama_url: &str,
    model: &str,
    png_path: &Path,
    prompt_markdown: &str,
    latex_display: &str,
) -> Result<StepCheckResult, String> {
    let png_bytes = fs::read(png_path).map_err(|e| format!("failed reading page PNG: {e}"))?;
    let b64 = STANDARD.encode(png_bytes);

    let formula_line = if latex_display.trim().is_empty() {
        String::new()
    } else {
        format!("\nFormula: {}", latex_display.trim())
    };
    let instruction = format!(
        "Problem: {}{formula_line}\n\n\
         Inspect ONLY the student's handwritten intermediate derivation steps in the image.\n\
         Do NOT reveal the final numeric or symbolic answer.\n\
         Do NOT complete the remaining steps for the student.\n\
         If the page is blank, set ok_so_far=false, line_ref=\"BLANK\", diagnosis=\"No derivation steps written yet\".\n\
         Return ONLY pure JSON:\n\
         {{\"ok_so_far\":true/false,\"line_ref\":\"e.g. LINE 3 or GENERAL\",\"diagnosis\":\"at most 12 words; NEVER reveal final answer\"}}",
        prompt_markdown.trim()
    );

    let url = format!("{}/api/chat", ollama_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "think": false,
        "keep_alive": "15m",
        "options": {
            "num_ctx": 3072,
            "num_gpu": 99,
            "temperature": 0.0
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
        .map_err(|e| format!("Ollama step-check failed ({url}): {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("Ollama HTTP {status}: {text}"));
    }

    let raw_json: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    parse_step_check_response(&raw_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_step_check_json() {
        let val = serde_json::json!({
            "message": {
                "content": "```json\n{\"ok_so_far\":false,\"line_ref\":\"LINE 3\",\"diagnosis\":\"Sign flip when moving term across equals\"}\n```"
            }
        });
        let res = parse_step_check_response(&val).unwrap();
        assert!(!res.ok_so_far);
        assert_eq!(res.line_ref, "LINE 3");
        assert!(res.diagnosis.contains("Sign flip"));
    }
}
