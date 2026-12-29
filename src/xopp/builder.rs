use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use flate2::write::GzEncoder;
use flate2::Compression;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XoppOrientation {
    Landscape,
    Portrait,
}

impl XoppOrientation {
    pub fn dimensions(&self) -> (f64, f64) {
        match self {
            Self::Landscape => (841.889764, 595.275591),
            Self::Portrait => (595.275591, 841.889764),
        }
    }
}

pub struct XoppPageSpec {
    pub card_png_path: PathBuf,
}

pub fn build_xopp_xml(pages: &[XoppPageSpec], orientation: XoppOrientation) -> Result<String, String> {
    let (pw, ph) = orientation.dimensions();
    let margin_x = 24.0;
    let margin_top = 18.0;
    let target_w = pw - 2.0 * margin_x;

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" standalone=\"no\"?>\n");
    xml.push_str("<xournal creator=\"xournalpp 1.3.8\" fileversion=\"4\">\n");
    xml.push_str("<title>ChronoLoch Dungeon Run</title>\n");

    for page in pages {
        let bytes = fs::read(&page.card_png_path)
            .map_err(|e| format!("failed reading card PNG {}: {e}", page.card_png_path.display()))?;
        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("failed decoding card PNG: {e}"))?;
        let aspect = (img.height() as f64) / (img.width().max(1) as f64);
        let draw_h = (target_w * aspect).min(ph * 0.48);
        let draw_w = draw_h / aspect;
        let left = (pw - draw_w) / 2.0;
        let right = left + draw_w;
        let bottom = margin_top + draw_h;
        let b64 = STANDARD.encode(&bytes);

        xml.push_str(&format!("<page width=\"{pw:.6}\" height=\"{ph:.6}\">\n"));
        xml.push_str("<background type=\"solid\" color=\"#000000ff\" style=\"graph\"/>\n");
        xml.push_str("<layer name=\"Quest Card\">\n");
        xml.push_str(&format!(
            "<image left=\"{left:.2}\" top=\"{margin_top:.2}\" right=\"{right:.2}\" bottom=\"{bottom:.2}\">{b64}</image>\n"
        ));
        xml.push_str("</layer>\n");
        xml.push_str("<layer name=\"Rozwiazanie\"/>\n");
        xml.push_str("</page>\n");
    }

    xml.push_str("</xournal>\n");
    Ok(xml)
}

pub fn write_xopp(path: &Path, pages: &[XoppPageSpec], orientation: XoppOrientation) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create xopp dir: {e}"))?;
    }
    let xml = build_xopp_xml(pages, orientation)?;
    let file = fs::File::create(path).map_err(|e| format!("create xopp file: {e}"))?;
    let mut encoder = GzEncoder::new(file, Compression::default());
    encoder
        .write_all(xml.as_bytes())
        .map_err(|e| format!("write gzip xml: {e}"))?;
    encoder.finish().map_err(|e| format!("finish gzip: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use image::{ImageBuffer, Rgba};
    use std::io::Read;

    #[test]
    fn generates_valid_dark_dual_layer_xopp() {
        let dir = std::env::temp_dir().join(format!("chronoloch-xopp-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let png = dir.join("card.png");
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(400, 100, Rgba([0, 0, 0, 255]));
        img.save(&png).unwrap();

        let out = dir.join("run.xopp");
        write_xopp(&out, &[XoppPageSpec { card_png_path: png }], XoppOrientation::Landscape).unwrap();

        let raw = fs::read(&out).unwrap();
        let mut decoder = GzDecoder::new(&raw[..]);
        let mut xml = String::new();
        decoder.read_to_string(&mut xml).unwrap();

        assert!(xml.contains("creator=\"xournalpp 1.3.8\" fileversion=\"4\""));
        assert!(xml.contains("width=\"841.889764\" height=\"595.275591\""));
        assert!(xml.contains("<background type=\"solid\" color=\"#000000ff\" style=\"graph\"/>"));
        assert!(xml.contains("<layer name=\"Quest Card\">"));
        assert!(xml.contains("<layer name=\"Rozwiazanie\"/>"));
        assert!(xml.contains("<image left="));

        let _ = fs::remove_dir_all(&dir);
    }
}
