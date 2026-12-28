//! Mengubah dump XML uiautomator menjadi daftar elemen ringkas (hemat token untuk LLM).
use crate::adb;

#[derive(Debug)]
pub struct Element {
    pub kind: String,
    pub text: String,
    pub desc: String,
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub clickable: bool,
    pub enabled: bool,
}

impl Element {
    pub fn line(&self) -> String {
        let mut s = self.kind.clone();
        if !self.text.is_empty() {
            s += &format!(" {:?}", self.text);
        }
        if !self.desc.is_empty() {
            s += &format!(" desc={:?}", self.desc);
        }
        if !self.id.is_empty() {
            s += &format!(" id={}", self.id);
        }
        s += &format!(" @({},{})", self.x, self.y);
        if self.clickable {
            s += " [bisa-diklik]";
        }
        if !self.enabled {
            s += " [nonaktif]";
        }
        s
    }
}

fn center(bounds: &str) -> Option<(i32, i32)> {
    let n: Vec<i32> = bounds
        .split(['[', ']', ','])
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect();
    match n[..] {
        [x1, y1, x2, y2] if x2 > x1 && y2 > y1 => Some(((x1 + x2) / 2, (y1 + y2) / 2)),
        _ => None,
    }
}

pub fn parse(xml: &str) -> Result<Vec<Element>, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| format!("XML UI rusak: {e}"))?;
    let mut out = Vec::new();
    for n in doc.descendants().filter(|n| n.has_tag_name("node")) {
        let a = |k| n.attribute(k).unwrap_or("").to_string();
        let Some((x, y)) = center(&a("bounds")) else { continue };
        let e = Element {
            kind: a("class").rsplit('.').next().unwrap_or("").to_string(),
            text: a("text"),
            desc: a("content-desc"),
            id: a("resource-id").rsplit("id/").next().unwrap_or("").to_string(),
            x,
            y,
            clickable: a("clickable") == "true",
            enabled: a("enabled") != "false",
        };
        if e.clickable || !e.text.is_empty() || !e.desc.is_empty() {
            out.push(e);
        }
    }
    Ok(out)
}

pub fn dump() -> Result<Vec<Element>, String> {
    const FILE: &str = "/sdcard/droidpilot_ui.xml";
    let mut last = String::new();
    // uiautomator kadang gagal saat layar masih bergerak; coba ulang.
    for _ in 0..3 {
        // Hapus dulu supaya dump lama tidak terbaca sebagai layar sekarang.
        adb::shell(&format!("rm -f {FILE}"))?;
        last = adb::shell(&format!("uiautomator dump {FILE}"))?;
        let xml = adb::raw(&["exec-out", "cat", FILE], adb::T)?.text();
        if xml.starts_with("<?xml") {
            return parse(&xml);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err(format!("tidak bisa membaca UI: {last}"))
}

/// Cocokkan persis dulu; kalau tidak ada, cocokkan sebagian (tanpa beda huruf besar/kecil).
pub fn find<'a>(els: &'a [Element], text: Option<&str>, id: Option<&str>) -> Vec<&'a Element> {
    if let Some(id) = id {
        return els.iter().filter(|e| e.id == id).collect();
    }
    let Some(t) = text.filter(|t| !t.is_empty()) else { return Vec::new() };
    let exact: Vec<_> = els.iter().filter(|e| e.text == t || e.desc == t).collect();
    if !exact.is_empty() {
        return exact;
    }
    let low = t.to_lowercase();
    els.iter()
        .filter(|e| e.text.to_lowercase().contains(&low) || e.desc.to_lowercase().contains(&low))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0"?><hierarchy>
      <node class="android.widget.FrameLayout" text="" content-desc="" resource-id="" clickable="false" bounds="[0,0][100,200]">
        <node class="android.widget.Button" text="Masuk" content-desc="" resource-id="com.x:id/btn" clickable="true" enabled="true" bounds="[10,20][30,60]"/>
        <node class="android.widget.TextView" text="Masuk ke akun" content-desc="" resource-id="" clickable="false" bounds="[0,0][50,10]"/>
      </node></hierarchy>"#;

    #[test]
    fn parses_and_finds() {
        let els = parse(XML).unwrap();
        assert_eq!(els.len(), 2);
        let hit = find(&els, Some("Masuk"), None);
        assert_eq!((hit.len(), hit[0].x, hit[0].y), (1, 20, 40));
        assert_eq!(find(&els, Some("masuk"), None).len(), 2);
        assert_eq!(find(&els, None, Some("btn")).len(), 1);
        assert!(find(&els, Some(""), None).is_empty());
    }
}
