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
struct OllamaOcrVerdict {
    #[serde(default)]
    has_handwriting: bool,
    #[serde(default)]
    transcribed_work: String,
    #[serde(default)]
    extracted_answer: String,
    #[serde(default)]
    extracted_units: String,
}

pub struct OllamaJudgeRequest<'a> {
    pub ollama_url: &'a str,
    pub model: &'a str,
    pub png_path: &'a Path,
    pub expected_expr: &'a str,
    pub expected_units: &'a str,
    pub hints_used: i64,
    pub elapsed_sec: i64,
    pub limit_sec: i64,
}

fn compute_grade(is_correct: bool, hints_used: i64, elapsed_sec: i64, limit_sec: i64) -> String {
    if !is_correct {
        "FAIL".to_string()
    } else if hints_used == 0 && elapsed_sec <= limit_sec {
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
    verdict: OllamaOcrVerdict,
    model: &str,
    expected_expr: &str,
    expected_units: &str,
    hints_used: i64,
    elapsed_sec: i64,
    limit_sec: i64,
) -> JudgeResult {
    let ans = verdict.extracted_answer.trim();
    if !verdict.has_handwriting || ans.is_empty() {
        let note = verdict.transcribed_work.trim();
        let feedback = if note.is_empty() {
            "Nie wykryto czytelnego wyniku koncowego na stronie (Blind OCR).".to_string()
        } else {
            format!("Brak czytelnego wyniku koncowego (OCR: {note}).")
        };
        return JudgeResult {
            grade: "FAIL".to_string(),
            is_correct: false,
            feedback,
            mistake_tag: None,
            source: format!("OLLAMA/{model}+BLIND_OCR"),
        };
    }

    let unit = verdict.extracted_units.trim();
    let combined = if unit.is_empty() {
        ans.to_string()
    } else {
        format!("{ans} {unit}")
    };

    if expected_expr.trim().is_empty() {
        return JudgeResult {
            grade: "FAIL".to_string(),
            is_correct: false,
            feedback: format!("OCR odczytal '{combined}', ale zadanie nie ma wzorca SymPy."),
            mistake_tag: None,
            source: format!("OLLAMA/{model}+BLIND_OCR"),
        };
    }

    match sympy_bridge::check_answer(&combined, expected_expr, expected_units) {
        Ok(sym) if sym.ok => {
            let grade = compute_grade(sym.is_correct, hints_used, elapsed_sec, limit_sec);
            let work_note = if verdict.transcribed_work.trim().is_empty() {
                String::new()
            } else {
                format!(" | Zapis: {}", verdict.transcribed_work.trim())
            };
            JudgeResult {
                grade,
                is_correct: sym.is_correct,
                feedback: format!("OCR: {combined} | {}{work_note}", sym.feedback),
                mistake_tag: if sym.is_correct { None } else { sym.mistake_tag },
                source: format!("OLLAMA/{model}+SYMPY"),
            }
        }
        Ok(sym) => JudgeResult {
            grade: "FAIL".to_string(),
            is_correct: false,
            feedback: format!(
                "OCR: {combined} | Blad SymPy: {}",
                sym.error.unwrap_or_else(|| "unknown".into())
            ),
            mistake_tag: None,
            source: format!("OLLAMA/{model}+SYMPY"),
        },
        Err(e) => JudgeResult {
            grade: "FAIL".to_string(),
            is_correct: false,
            feedback: format!("OCR: {combined} | Nie udalo sie uruchomic SymPy: {e}"),
            mistake_tag: None,
            source: format!("OLLAMA/{model}+SYMPY"),
        },
    }
}

fn parse_ollama_response(raw_json: &serde_json::Value) -> Result<OllamaOcrVerdict, String> {
    let content = raw_json["message"]["content"]
        .as_str()
        .ok_or_else(|| "Ollama response missing message.content".to_string())?;
    let block = extract_json_block(content)?;
    serde_json::from_str::<OllamaOcrVerdict>(&block)
        .map_err(|e| format!("invalid Ollama OCR JSON: {e} ({block})"))
}

/// Blind OCR: sends ONLY the user's handwriting PNG (no problem statement, no solution steps)
/// so the VLM cannot hallucinate or copy the expected answer on a blank/incomplete sheet.
pub fn judge_tier2_ollama(req: &OllamaJudgeRequest<'_>) -> Result<JudgeResult, String> {
    let png_bytes = fs::read(req.png_path).map_err(|e| format!("failed reading page PNG: {e}"))?;
    let b64 = STANDARD.encode(png_bytes);

    let instruction = "Ten obrazek zawiera WYLACZNIE odreczne pismo ucznia na czarnej siatce (bez tresci zadania).\n\
         NIE rozwiazuj zadnego zadania i NIE zgaduj wyniku.\n\
         Przepisz wylacznie to, co FAKTYCZNIE widac na obrazku.\n\
         Jesli obrazek jest pusty lub nie ma wyraznie zapisanego wyniku koncowego, ustaw has_handwriting=false oraz extracted_answer=\"\".\n\
         Zwroc wylacznie czysty JSON:\n\
         {\"has_handwriting\":true/false,\"transcribed_work\":\"krotko co widac na kartce\",\"extracted_answer\":\"sam wynik koncowy w skladni SymPy np. 10, x**2/2, -cos(x), albo ''\",\"extracted_units\":\"zapisana jednostka SI np. m/s^2 albo ''\"}";

    let url = format!("{}/api/chat", req.ollama_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "model": req.model,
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
    fn parses_blind_ocr_response() {
        let val = serde_json::json!({
            "message": {
                "content": "```json\n{\"has_handwriting\":false,\"transcribed_work\":\"\",\"extracted_answer\":\"\",\"extracted_units\":\"\"}\n```"
            }
        });
        let v = parse_ollama_response(&val).unwrap();
        assert!(!v.has_handwriting);
        assert!(v.extracted_answer.is_empty());
    }

    #[test]
    fn blank_or_empty_answer_always_fails() {
        let blank = OllamaOcrVerdict {
            has_handwriting: false,
            transcribed_work: String::new(),
            extracted_answer: "10".into(),
            extracted_units: String::new(),
        };
        let r1 = merge_with_sympy(blank, "qwen3.5:9b", "10", "", 0, 10, 180);
        assert!(!r1.is_correct);
        assert_eq!(r1.grade, "FAIL");

        let empty_ans = OllamaOcrVerdict {
            has_handwriting: true,
            transcribed_work: "tylko bazgroly".into(),
            extracted_answer: String::new(),
            extracted_units: String::new(),
        };
        let r2 = merge_with_sympy(empty_ans, "qwen3.5:9b", "10", "", 0, 10, 180);
        assert!(!r2.is_correct);
        assert_eq!(r2.grade, "FAIL");
    }
}
