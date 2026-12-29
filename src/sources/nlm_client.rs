use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

use super::lecture_ranker::NlmSource;

fn nlm_binary() -> PathBuf {
    if let Some(home) = dirs::home_dir() {
        let local = home.join(".local/bin/nlm");
        if local.exists() {
            return local;
        }
    }
    PathBuf::from("nlm")
}

pub fn list_sources(notebook_id: &str) -> Result<Vec<NlmSource>, String> {
    let out = Command::new(nlm_binary())
        .args(["source", "list", notebook_id, "--json"])
        .output()
        .map_err(|e| format!("failed to run nlm source list: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("nlm source list failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str::<Vec<NlmSource>>(&stdout)
        .map_err(|e| format!("invalid nlm source list JSON: {e}"))
}

pub fn query_notebook(
    notebook_id: &str,
    source_ids: &[String],
    prompt: &str,
    timeout_sec: u32,
) -> Result<String, String> {
    let mut cmd = Command::new(nlm_binary());
    cmd.args(["notebook", "query", notebook_id, prompt]);
    if !source_ids.is_empty() {
        cmd.args(["--source-ids", &source_ids.join(",")]);
    }
    cmd.args([
        "--new-conversation",
        "--json",
        "--timeout",
        &timeout_sec.to_string(),
    ]);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to run nlm notebook query: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("nlm notebook query failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    Ok(extract_answer_text(&stdout))
}

pub fn delete_source(source_id: &str) -> Result<(), String> {
    let out = Command::new(nlm_binary())
        .args(["source", "delete", source_id, "--confirm"])
        .output()
        .map_err(|e| format!("failed to run nlm source delete: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("nlm source delete failed: {}", stderr.trim()));
    }
    Ok(())
}

pub fn add_text_source(notebook_id: &str, title: &str, text: &str) -> Result<(), String> {
    let out = Command::new(nlm_binary())
        .args([
            "source",
            "add",
            notebook_id,
            "--text",
            text,
            "--title",
            title,
            "--wait",
            "--wait-timeout",
            "120",
        ])
        .output()
        .map_err(|e| format!("failed to run nlm source add: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("nlm source add failed: {}", stderr.trim()));
    }
    Ok(())
}

fn extract_answer_text(raw: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(raw) {
        if let Some(s) = val.get("answer").and_then(Value::as_str) {
            return s.to_string();
        }
        if let Some(s) = val
            .get("value")
            .and_then(|v| v.get("answer"))
            .and_then(Value::as_str)
        {
            return s.to_string();
        }
        if let Some(s) = val.get("response").and_then(Value::as_str) {
            return s.to_string();
        }
        if let Some(s) = val.as_str() {
            return s.to_string();
        }
    }
    raw.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_answer_from_nlm_json_shapes() {
        assert_eq!(
            extract_answer_text(r#"{"answer":"hello world","conversation_id":"abc"}"#),
            "hello world"
        );
        assert_eq!(
            extract_answer_text(r#"{"value":{"answer":"nested"}}"#),
            "nested"
        );
        assert_eq!(extract_answer_text("plain text"), "plain text");
    }
}
