use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct ValidateResponse {
    pub ok: bool,
    #[serde(default)]
    pub valid: bool,
    #[serde(default)]
    pub simplified: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CheckResponse {
    pub ok: bool,
    #[serde(default)]
    pub is_correct: bool,
    #[serde(default)]
    pub mistake_tag: Option<String>,
    #[serde(default)]
    pub feedback: String,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardRenderRequest {
    pub room_label: String,
    pub kind: String,
    pub title: String,
    pub limit_str: String,
    pub reward_str: String,
    pub prompt_text: String,
    pub latex_lines: Vec<String>,
    pub output_png: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CardRenderResponse {
    pub ok: bool,
    #[serde(default)]
    pub width: u32,
    #[serde(default)]
    pub height: u32,
    #[serde(default)]
    pub error: Option<String>,
}

pub fn scripts_dir() -> PathBuf {
    let local = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts");
    if local.exists() {
        return local;
    }
    PathBuf::from("scripts")
}

fn run_uv_python(script: &Path, packages: &[&str], payload_json: &str) -> Result<String, String> {
    let mut cmd = Command::new("uv");
    cmd.arg("run");
    for pkg in packages {
        cmd.args(["--with", pkg]);
    }
    cmd.args(["python3", &script.to_string_lossy()]);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn uv python script: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload_json.as_bytes())
            .map_err(|e| format!("failed writing stdin: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("failed waiting for python script: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("python script error: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn validate_expr(expr: &str) -> Result<ValidateResponse, String> {
    let script = scripts_dir().join("verify_math.py");
    let body = serde_json::json!({ "action": "validate", "expr": expr }).to_string();
    let stdout = run_uv_python(&script, &["sympy"], &body)?;
    serde_json::from_str(&stdout).map_err(|e| format!("invalid validate JSON: {e} ({stdout})"))
}

pub fn check_answer(
    user: &str,
    expected: &str,
    expected_units: &str,
) -> Result<CheckResponse, String> {
    let script = scripts_dir().join("verify_math.py");
    let body = serde_json::json!({
        "action": "check",
        "user": user,
        "expected": expected,
        "expected_units": expected_units,
        "tolerance": 1e-3,
    })
    .to_string();
    let stdout = run_uv_python(&script, &["sympy"], &body)?;
    serde_json::from_str(&stdout).map_err(|e| format!("invalid check JSON: {e} ({stdout})"))
}

pub fn render_quest_card(req: &CardRenderRequest) -> Result<CardRenderResponse, String> {
    let script = scripts_dir().join("render_card.py");
    let body = serde_json::to_string(req).map_err(|e| e.to_string())?;
    let stdout = run_uv_python(&script, &["matplotlib"], &body)?;
    serde_json::from_str(&stdout).map_err(|e| format!("invalid render JSON: {e} ({stdout})"))
}
