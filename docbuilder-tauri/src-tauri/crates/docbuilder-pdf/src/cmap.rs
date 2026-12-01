//! Parser minimo di CMap `ToUnicode` (bfchar / bfrange).
use std::collections::HashMap;

fn hex_tokens(s: &str) -> Vec<String> {
    // restituisce i token "<...>" e i marcatori "[" "]" come stringhe
    let mut out = vec![];
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'<' if b.get(i + 1) != Some(&b'<') => {
                let j = s[i..].find('>').map(|j| i + j).unwrap_or(b.len() - 1);
                out.push(s[i..=j].to_string());
                i = j + 1;
            }
            b'[' => {
                out.push("[".into());
                i += 1
            }
            b']' => {
                out.push("]".into());
                i += 1
            }
            _ => i += 1,
        }
    }
    out
}

fn hex_val(tok: &str) -> Option<u32> {
    u32::from_str_radix(tok.trim_matches(|c| c == '<' || c == '>').trim(), 16).ok()
}

fn utf16_hex(tok: &str) -> String {
    let h: String = tok
        .trim_matches(|c| c == '<' || c == '>')
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let units: Vec<u16> = (0..h.len() / 4)
        .filter_map(|i| u16::from_str_radix(&h[i * 4..i * 4 + 4], 16).ok())
        .collect();
    String::from_utf16_lossy(&units)
}

/// codice del carattere -> testo Unicode
pub fn parse_to_unicode(data: &[u8]) -> HashMap<u32, String> {
    let text = String::from_utf8_lossy(data);
    let mut map = HashMap::new();
    let mut rest: &str = &text;
    while let Some(p) = rest.find("beginbf") {
        let kind_range = rest[p..].starts_with("beginbfrange");
        let body_start = p + if kind_range {
            "beginbfrange".len()
        } else {
            "beginbfchar".len()
        };
        let end_tag = if kind_range {
            "endbfrange"
        } else {
            "endbfchar"
        };
        let Some(e) = rest[body_start..].find(end_tag) else {
            break;
        };
        let body = &rest[body_start..body_start + e];
        let toks = hex_tokens(body);
        if kind_range {
            let mut i = 0;
            while i + 2 < toks.len() {
                let (Some(lo), Some(hi)) = (hex_val(&toks[i]), hex_val(&toks[i + 1])) else {
                    break;
                };
                if toks[i + 2] == "[" {
                    let mut k = i + 3;
                    let mut code = lo;
                    while k < toks.len() && toks[k] != "]" {
                        map.insert(code, utf16_hex(&toks[k]));
                        code += 1;
                        k += 1;
                    }
                    i = k + 1;
                } else {
                    let base = utf16_hex(&toks[i + 2]);
                    let first = base.chars().next().map(|c| c as u32).unwrap_or(0);
                    let tail: String = base.chars().skip(1).collect();
                    for (n, code) in (lo..=hi.min(lo + 0xFFFF)).enumerate() {
                        let ch = char::from_u32(first + n as u32).unwrap_or('\u{FFFD}');
                        map.insert(code, format!("{ch}{tail}"));
                    }
                    i += 3;
                }
            }
        } else {
            for pair in toks.chunks(2) {
                if let [a, b] = pair
                    && let Some(code) = hex_val(a)
                {
                    map.insert(code, utf16_hex(b));
                }
            }
        }
        rest = &rest[body_start + e + end_tag.len()..];
    }
    map
}
