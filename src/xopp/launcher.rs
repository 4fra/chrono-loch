use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn launch_xournalpp(xopp_path: &Path) -> Result<(), String> {
    if !xopp_path.exists() {
        return Err(format!("XOPP file not found: {}", xopp_path.display()));
    }
    Command::new("xournalpp")
        .arg(xopp_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("failed launching xournalpp: {e}"))?;
    Ok(())
}

/// Exports a single 1-indexed page from `.xopp` to PNG via `xournalpp -i`.
/// Handles both single-page (`page.png`) and multi-page (`page-N.png`) output conventions.
pub fn export_page_png(xopp_path: &Path, page_number: i64, out_dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("create export dir: {e}"))?;
    let base = out_dir.join("export.png");
    let _ = fs::remove_file(&base);
    if let Ok(entries) = fs::read_dir(out_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("export") && name.ends_with(".png") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    let status = Command::new("xournalpp")
        .arg("-i")
        .arg(&base)
        .arg(xopp_path)
        .status()
        .map_err(|e| format!("failed running xournalpp -i: {e}"))?;
    if !status.success() {
        return Err(format!("xournalpp -i exited with {status}"));
    }

    let indexed = out_dir.join(format!("export-{page_number}.png"));
    if indexed.exists() {
        return Ok(indexed);
    }
    if base.exists() {
        return Ok(base);
    }
    Err(format!(
        "exported PNG for page {page_number} not found in {}",
        out_dir.display()
    ))
}

/// Checks that the saved `.xopp` page contains user ink/text, strips the printed
/// `Quest Card` layer, and exports a handwriting-only PNG for blind OCR grading.
pub fn export_handwriting_png(
    xopp_path: &Path,
    page_number: i64,
    out_dir: &Path,
) -> Result<PathBuf, String> {
    let stats = super::inspector::inspect_page_ink(xopp_path, page_number)?;
    if stats.is_empty() {
        return Err(
            "Pusta strona w zapisanym .xopp (0 pociagniec piorka). Napisz rozwiazanie i zapisz plik (Ctrl+S lub Ctrl+Alt+Enter)."
                .to_string(),
        );
    }
    fs::create_dir_all(out_dir).map_err(|e| format!("create export dir: {e}"))?;
    let hw_xopp = out_dir.join("handwriting_only.xopp");
    super::inspector::write_handwriting_only_xopp(xopp_path, &hw_xopp)?;
    export_page_png(&hw_xopp, page_number, out_dir)
}
