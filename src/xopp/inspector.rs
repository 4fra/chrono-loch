use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageInkStats {
    pub stroke_count: usize,
    pub text_count: usize,
    pub total_points: usize,
}

impl PageInkStats {
    pub fn is_empty(&self) -> bool {
        self.stroke_count == 0 && self.text_count == 0
    }
}

fn read_xopp_xml(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("failed reading {}: {e}", path.display()))?;
    let mut decoder = GzDecoder::new(&bytes[..]);
    let mut xml = String::new();
    decoder
        .read_to_string(&mut xml)
        .map_err(|e| format!("failed decompressing .xopp {}: {e}", path.display()))?;
    Ok(xml)
}

fn strip_quest_card_layers(xml: &str) -> String {
    let re_full = Regex::new(r#"(?s)<layer\s+name="Quest Card"[^>]*>.*?</layer>\s*"#).unwrap();
    let re_self = Regex::new(r#"<layer\s+name="Quest Card"[^/>]*/>\s*"#).unwrap();
    let without_full = re_full.replace_all(xml, "");
    re_self.replace_all(&without_full, "").to_string()
}

fn extract_page_xml(xml: &str, page_number: i64) -> Option<String> {
    let re_page = Regex::new(r"(?s)<page\b[^>]*>.*?</page>").unwrap();
    let idx = (page_number.max(1) - 1) as usize;
    let found = re_page.find_iter(xml).nth(idx).map(|m| m.as_str().to_string());
    found
}

pub fn inspect_page_ink(xopp_path: &Path, page_number: i64) -> Result<PageInkStats, String> {
    let xml = read_xopp_xml(xopp_path)?;
    let Some(page_xml) = extract_page_xml(&xml, page_number) else {
        return Err(format!("Page {page_number} not found in {}", xopp_path.display()));
    };
    let user_xml = strip_quest_card_layers(&page_xml);

    let re_stroke = Regex::new(r"(?s)<stroke\b[^>]*>(.*?)</stroke>").unwrap();
    let mut stroke_count = 0usize;
    let mut total_points = 0usize;
    for cap in re_stroke.captures_iter(&user_xml) {
        stroke_count += 1;
        let coords = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        let nums = coords.split_whitespace().count();
        total_points += nums / 2;
    }

    let re_text = Regex::new(r"(?s)<(?:text|teximage)\b[^>]*>").unwrap();
    let text_count = re_text.find_iter(&user_xml).count();

    Ok(PageInkStats {
        stroke_count,
        text_count,
        total_points,
    })
}

/// Writes a copy of `src_xopp` without the printed `Quest Card` layers
/// so exported PNGs contain only user handwriting.
pub fn write_handwriting_only_xopp(src_xopp: &Path, dst_xopp: &Path) -> Result<(), String> {
    let xml = read_xopp_xml(src_xopp)?;
    let stripped = strip_quest_card_layers(&xml);
    // Guarantee every page still has at least one <layer> element for Xournal++ compatibility.
    let re_page = Regex::new(r"(?s)(<page\b[^>]*>)(.*?)(</page>)").unwrap();
    let cleaned = re_page.replace_all(&stripped, |caps: &regex::Captures<'_>| {
        let body = &caps[2];
        if body.contains("<layer") {
            caps[0].to_string()
        } else {
            format!("{}{}<layer name=\"Empty\"/>\n{}", &caps[1], body, &caps[3])
        }
    });

    if let Some(parent) = dst_xopp.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let file = fs::File::create(dst_xopp).map_err(|e| format!("create hw xopp: {e}"))?;
    let mut encoder = GzEncoder::new(file, Compression::default());
    encoder
        .write_all(cleaned.as_bytes())
        .map_err(|e| format!("write hw xopp: {e}"))?;
    encoder.finish().map_err(|e| format!("finish hw xopp: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_gz(path: &Path, xml: &str) {
        let file = fs::File::create(path).unwrap();
        let mut enc = GzEncoder::new(file, Compression::default());
        enc.write_all(xml.as_bytes()).unwrap();
        enc.finish().unwrap();
    }

    #[test]
    fn detects_blank_page_and_strips_quest_card_layer() {
        let dir = std::env::temp_dir().join(format!("chronoloch-insp-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();

        let blank = dir.join("blank.xopp");
        write_gz(
            &blank,
            r##"<?xml version="1.0"?><xournal fileversion="4"><page width="841" height="595"><background type="solid" color="#000000ff" style="graph"/><layer name="Quest Card"><image left="0" top="0" right="10" bottom="10">AAA</image></layer><layer name="Rozwiazanie"/></page></xournal>"##,
        );
        let stats = inspect_page_ink(&blank, 1).unwrap();
        assert!(stats.is_empty());

        let filled = dir.join("filled.xopp");
        write_gz(
            &filled,
            r##"<?xml version="1.0"?><xournal fileversion="4"><page width="841" height="595"><background type="solid" color="#000000ff" style="graph"/><layer name="Quest Card"><image left="0" top="0" right="10" bottom="10">AAA</image></layer><layer name="Rozwiazanie"><stroke tool="pen" color="#ffffffff" width="1.4">10 20 30 40 50 60 70 80</stroke></layer></page></xournal>"##,
        );
        let fstats = inspect_page_ink(&filled, 1).unwrap();
        assert_eq!(fstats.stroke_count, 1);
        assert_eq!(fstats.total_points, 4);

        let hw = dir.join("hw.xopp");
        write_handwriting_only_xopp(&filled, &hw).unwrap();
        let hw_xml = read_xopp_xml(&hw).unwrap();
        assert!(!hw_xml.contains("Quest Card"));
        assert!(hw_xml.contains("<stroke"));

        let _ = fs::remove_dir_all(&dir);
    }
}
