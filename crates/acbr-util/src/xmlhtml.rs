// SPDX-License-Identifier: LGPL-2.1-or-later
//! Portable XML/HTML helpers from `ACBrUtil.XMLHTML` (SVN r49422).
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

pub fn xml_esta_utf8(xml: &str) -> bool {
    let start = xml
        .get(..xml.len().min(50))
        .unwrap_or(xml)
        .to_ascii_lowercase();
    start
        .find("encoding")
        .zip(start.find("utf-8"))
        .map(|(a, b)| b > a)
        .unwrap_or(false)
}

pub fn xml_esta_utf8_bom(xml: &str) -> bool {
    xml.as_bytes().starts_with(&[0xEF, 0xBB, 0xBF])
}
pub fn remover_utf8_bom(xml: &str) -> String {
    xml.strip_prefix('\u{feff}').unwrap_or(xml).to_string()
}
pub fn converte_ansi_bytes_to_utf8(bytes: &[u8]) -> String {
    crate::decode_to_string(bytes, false)
}
pub fn converte_xml_to_utf8(xml: &str) -> String {
    if xml_esta_utf8(xml) {
        xml.to_string()
    } else {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>{}",
            remover_declaracao_xml(xml, false)
        )
    }
}
pub fn converte_ansi_to_utf8(xml: &str) -> String {
    let content = remover_declaracao_xml(xml, false);
    if content.contains('<') && content.contains('>') {
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>{content}")
    } else {
        content
    }
}
pub fn converte_xml_to_native_string(xml: &str) -> String {
    if xml_esta_utf8(xml) {
        remover_declaracao_xml(xml, false)
    } else {
        xml.to_string()
    }
}

pub fn obtem_declaracao_xml(xml: &str) -> Option<String> {
    let start = xml.find("<?")?;
    let end = xml[start..].find("?>")? + start + 2;
    Some(xml[start..end].to_string())
}
pub fn remover_declaracao_xml(xml: &str, all: bool) -> String {
    let Some(decl) = obtem_declaracao_xml(xml) else {
        return xml.to_string();
    };
    if all {
        xml.replace(&decl, "")
    } else {
        xml.replacen(&decl, "", 1)
    }
}

pub fn inserir_declaracao_xml_se_necessario(xml: &str, declaration: &str) -> String {
    if !declaration.starts_with("<?")
        || !declaration.ends_with("?>")
        || obtem_declaracao_xml(xml).is_some()
    {
        xml.to_string()
    } else {
        format!("{declaration}{xml}")
    }
}
pub fn inserir_declaracao_xml_utf8_se_necessario(xml: &str) -> String {
    inserir_declaracao_xml_se_necessario(xml, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
}

pub fn parse_text(text: &str, decode: bool) -> String {
    if decode {
        decode_html_entities(text)
    } else {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#39;")
    }
}
pub fn ler_tag_xml(xml: &str, tag: &str, ignore_case: bool) -> Option<String> {
    let needle = if ignore_case {
        xml.to_ascii_lowercase()
    } else {
        xml.to_string()
    };
    let t = if ignore_case {
        tag.to_ascii_lowercase()
    } else {
        tag.to_string()
    };
    let open = format!("<{t}");
    let p = needle.find(&open)?;
    let after = p + open.len();
    let close = needle[after..].find('>')? + after + 1;
    let end = needle[close..].find(&format!("</{t}>"))? + close;
    Some(xml[close..end].to_string())
}
pub fn separa_dados(
    xml: &str,
    tag: &str,
    keep_tag: bool,
    allow_prefix: bool,
    ignore_case: bool,
) -> String {
    let mut candidates = vec![tag.to_string()];
    if allow_prefix && !tag.contains(':') {
        let lower = if ignore_case {
            xml.to_ascii_lowercase()
        } else {
            xml.to_string()
        };
        let marker = format!(
            ":{}",
            if ignore_case {
                tag.to_ascii_lowercase()
            } else {
                tag.to_string()
            }
        );
        if let Some(i) = lower.find(&marker) {
            if let Some(open) = xml[..i].rfind('<') {
                let prefix = xml[open + 1..i].to_string();
                if !prefix.is_empty() {
                    candidates.push(format!("{prefix}:{tag}"));
                }
            }
        }
    }
    for t in candidates {
        let needle = if ignore_case {
            xml.to_ascii_lowercase()
        } else {
            xml.to_string()
        };
        let tt = if ignore_case {
            t.to_ascii_lowercase()
        } else {
            t
        };
        let open = format!("<{tt}");
        let mut pos = 0;
        while let Some(rel) = needle[pos..].find(&open) {
            let start = pos + rel;
            let after = start + open.len();
            if needle
                .as_bytes()
                .get(after)
                .map(|b| *b == b'>' || *b == b' ')
                .unwrap_or(false)
            {
                if keep_tag {
                    if let Some(end) = needle[after..].find(&format!("/{tt}>")) {
                        return xml[start..after + end + tt.len() + 2].to_string();
                    }
                } else if let Some(gt) = needle[after..].find('>') {
                    let content = after + gt + 1;
                    if let Some(end) = needle[content..].find(&format!("</{tt}>")) {
                        return xml[content..content + end].to_string();
                    }
                }
            }
            pos = start + 1
        }
    }
    String::new()
}
pub fn separa_dados_array(
    xml: &str,
    tags: &[&str],
    keep_tag: bool,
    allow_prefix: bool,
    ignore_case: bool,
) -> String {
    for tag in tags {
        let found = separa_dados(xml, tag, keep_tag, allow_prefix, ignore_case);
        if !found.trim().is_empty() {
            return found.trim().to_string();
        }
    }
    String::new()
}
pub fn achar_proxima_tag(input: &str, start: usize) -> Option<(String, usize)> {
    let mut p = input.get(start.saturating_sub(1)..)?.find('<')? + start.saturating_sub(1);
    loop {
        let next = input[p + 1..].find('<').map(|v| p + 1 + v);
        let end = input[p + 1..].find('>').map(|v| p + 1 + v);
        let e = end?;
        if next.map(|x| x < e).unwrap_or(false) {
            p = next.unwrap();
            continue;
        }
        return Some((input[p..=e].to_ascii_lowercase(), p + 1));
    }
}
pub fn strip_html(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(end) = rest[i..].find('>') else {
            out.push_str(&rest[i..]);
            return out;
        };
        rest = &rest[i + end + 1..]
    }
    out.push_str(rest);
    out
}
pub fn encontrar_inicio_final_tag(input: &str, tag: &str, offset: usize) -> Option<(usize, usize)> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = input.get(offset..)?.find(&open)? + offset + open.len();
    let end = input.rfind(&close)?;
    if end < start {
        None
    } else {
        Some((start + 1, end + 1))
    }
}
pub fn filtrar_texto_xml(
    input: &str,
    remove_spaces: bool,
    remove_accents: bool,
    replace_linebreaks: bool,
    linebreak: &str,
) -> String {
    let mut s = if remove_accents {
        crate::tira_acentos(input)
    } else {
        input.to_string()
    };
    s = parse_text(&s, false);
    if remove_spaces {
        while s.contains("  ") {
            s = s.replace("  ", " ")
        }
    }
    if replace_linebreaks {
        s = crate::change_line_break(&s, linebreak)
    }
    s.trim().to_string()
}
pub fn reverter_filtro_texto_xml(input: &str) -> String {
    let s = input.trim();
    if s.contains("<![CDATA[") {
        return s.replace("<![CDATA[", "").replace("]]>", "");
    }
    decode_html_entities(s)
}
pub fn get_named_entity(entity: &str) -> Option<&'static str> {
    Some(match entity {
        "&nbsp;" => " ",
        "&amp;" => "&",
        "&lt;" => "<",
        "&gt;" => ">",
        "&quot;" => "\"",
        "&#39;" | "&apos;" => "'",
        "&cent;" => "¢",
        "&pound;" => "£",
        "&yen;" => "¥",
        "&euro;" => "€",
        "&copy;" => "©",
        "&reg;" => "®",
        "&Agrave;" => "À",
        "&Aacute;" => "Á",
        "&Acirc;" => "Â",
        "&Atilde;" => "Ã",
        "&Auml;" => "Ä",
        "&Ccedil;" => "Ç",
        "&Egrave;" => "È",
        "&Eacute;" => "É",
        "&Ecirc;" => "Ê",
        "&Euml;" => "Ë",
        "&Igrave;" => "Ì",
        "&Iacute;" => "Í",
        "&Icirc;" => "Î",
        "&Iuml;" => "Ï",
        "&Ograve;" => "Ò",
        "&Oacute;" => "Ó",
        "&Ocirc;" => "Ô",
        "&Otilde;" => "Õ",
        "&Ouml;" => "Ö",
        "&Ugrave;" => "Ù",
        "&Uacute;" => "Ú",
        "&Ucirc;" => "Û",
        "&Uuml;" => "Ü",
        "&agrave;" => "à",
        "&aacute;" => "á",
        "&acirc;" => "â",
        "&atilde;" => "ã",
        "&auml;" => "ä",
        "&ccedil;" => "ç",
        "&egrave;" => "è",
        "&eacute;" => "é",
        "&ecirc;" => "ê",
        "&euml;" => "ë",
        "&igrave;" => "ì",
        "&iacute;" => "í",
        "&icirc;" => "î",
        "&iuml;" => "ï",
        "&ograve;" => "ò",
        "&oacute;" => "ó",
        "&ocirc;" => "ô",
        "&otilde;" => "õ",
        "&ouml;" => "ö",
        "&ugrave;" => "ù",
        "&uacute;" => "ú",
        "&ucirc;" => "û",
        "&uuml;" => "ü",
        _ => return None,
    })
}
pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[..=end];
        let decoded = if let Some(n) = entity
            .strip_prefix("&#x")
            .or_else(|| entity.strip_prefix("&#X"))
            .and_then(|x| x.strip_suffix(';'))
            .and_then(|x| u32::from_str_radix(x, 16).ok())
            .or_else(|| {
                entity
                    .strip_prefix("&#")
                    .and_then(|x| x.strip_suffix(';'))
                    .and_then(|x| x.parse().ok())
            }) {
            char::from_u32(n).map(|c| c.to_string())
        } else {
            get_named_entity(entity).map(ToString::to_string)
        };
        if let Some(d) = decoded {
            out.push_str(&d)
        } else {
            out.push_str(entity)
        }
        rest = &rest[end + 1..]
    }
    out.push_str(rest);
    out
}
pub fn xml4line(input: &str) -> String {
    let s = input
        .replace("\r\n", "")
        .replace('\r', "")
        .replace('\n', "")
        + "<";
    let mut lines = Vec::new();
    let mut rest = s.as_str();
    while let Some(i) = rest.find("><") {
        lines.push(&rest[..=i]);
        rest = &rest[i + 1..];
    }
    if rest.len() > 1 {
        lines.push(rest);
    }
    lines.join("\n") + "\n"
}
pub fn url_encode_rfc3986(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char)
        } else {
            out.push_str(&format!("%{b:02X}"))
        }
    }
    out
}
pub fn url_decode_rfc3986(input: &str) -> String {
    let b = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (
                (b[i + 1] as char).to_digit(16),
                (b[i + 2] as char).to_digit(16),
            ) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1
    }
    String::from_utf8_lossy(&out).into_owned()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xml_helpers() {
        assert_eq!(
            ler_tag_xml("<Doc><UF>SC</UF></Doc>", "UF", true).as_deref(),
            Some("SC")
        );
        assert_eq!(
            separa_dados("<n:UF>SC</n:UF>", "UF", false, true, true),
            "SC"
        );
        assert_eq!(strip_html("a<b>c</b>"), "ac");
        assert_eq!(
            obtem_declaracao_xml("<?xml version=\"1.0\"?><x/>"),
            Some("<?xml version=\"1.0\"?>".into())
        );
    }
    #[test]
    fn entities_and_urls() {
        assert_eq!(
            decode_html_entities("A &amp; &#x1F600; &aacute;"),
            "A & 😀 á"
        );
        assert_eq!(url_encode_rfc3986("a b/é"), "a%20b%2F%C3%A9");
        assert_eq!(url_decode_rfc3986("a%20b"), "a b");
        assert_eq!(parse_text("<a&\"", false), "&lt;a&amp;&quot;");
    }
}
