// SPDX-License-Identifier: LGPL-2.1-or-later
//! Portable file/string helpers from `ACBrUtil.FilesIO` (SVN r49422).
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

pub fn compare_versions(a: &str, b: &str, delimiter: char) -> f64 {
    if a.trim() == b.trim() {
        return 0.0;
    }
    let aa: Vec<_> = a.split(delimiter).collect();
    let bb: Vec<_> = b.split(delimiter).collect();
    let levels = aa.len().max(bb.len());
    let mut result = 0.0;
    for i in 0..levels {
        let normalize = |part: &str| {
            let p = part.trim();
            if p.is_empty() {
                "000000000".to_string()
            } else if p.bytes().all(|c| c.is_ascii_digit()) {
                format!("{:0>9}", p)
            } else {
                p.to_string()
            }
        };
        let x = normalize(aa.get(i).copied().unwrap_or(""));
        let y = normalize(bb.get(i).copied().unwrap_or(""));
        if x != y {
            let factor = libm::pow(10.0, (levels - i - 1) as f64);
            result += if x > y { factor } else { -factor };
        }
    }
    result
}

pub fn str_crypt(input: &[u8], key: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return input.to_vec();
    }
    input
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let x = b ^ key[(i + 1) % key.len()];
            if x == 0 {
                *b
            } else {
                x
            }
        })
        .collect()
}
pub fn soma_ascii(input: &[u8]) -> i32 {
    input.iter().map(|b| i32::from(*b)).sum()
}
pub fn string_crc16(input: &[u8]) -> u16 {
    let mut crc = 0u16;
    for byte in input {
        let mut data = *byte;
        for _ in 0..8 {
            if ((data & 1) ^ (crc as u8 & 1)) != 0 {
                crc = (crc >> 1) ^ 0xA001
            } else {
                crc >>= 1
            }
            data >>= 1
        }
    }
    crc
}
pub fn string_crc_ccitt(input: &[u8], initial: u16, polynomial: u16) -> u16 {
    let mut crc = u32::from(initial);
    for b in input {
        for j in 0..8 {
            let bit = (b >> (7 - j)) & 1;
            let c15 = (crc >> 15) & 1;
            crc <<= 1;
            if c15 ^ u32::from(bit) != 0 {
                crc ^= u32::from(polynomial)
            }
        }
    }
    crc as u16
}
pub fn application_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
}
pub fn copy_file_to(from: impl AsRef<Path>, to: impl AsRef<Path>) -> std::io::Result<u64> {
    fs::copy(from, to)
}
pub fn write_to_file(
    path: impl AsRef<Path>,
    bytes: &[u8],
    force_directory: bool,
) -> std::io::Result<()> {
    write_to_txt(path, bytes, false, false, force_directory)
}
pub fn write_to_txt(
    path: impl AsRef<Path>,
    bytes: &[u8],
    append_if_exists: bool,
    add_line_break: bool,
    force_directory: bool,
) -> std::io::Result<()> {
    use std::io::Write;
    let p = path.as_ref();
    if p.as_os_str().is_empty() {
        return Ok(());
    }
    if force_directory {
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?
        }
    }
    let exists = p.exists();
    if exists && bytes.is_empty() {
        return Ok(());
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).write(true);
    if append_if_exists && exists {
        options.append(true);
    } else {
        options.truncate(true);
    }
    let mut f = options.open(p)?;
    f.write_all(bytes)?;
    if add_line_break {
        f.write_all(if cfg!(windows) { b"\r\n" } else { b"\n" })?
    }
    Ok(())
}
pub fn write_log(path: impl AsRef<Path>, bytes: &[u8], append: bool) -> std::io::Result<()> {
    write_to_txt(path, bytes, append, true, false)
}

pub fn translate_unprintable(bytes: &[u8]) -> String {
    let mut s = String::new();
    for b in bytes {
        let token = match b {
            0 => "[NUL]",
            1 => "[SOH]",
            2 => "[STX]",
            3 => "[ETX]",
            5 => "[ENQ]",
            6 => "[ACK]",
            9 => "[TAB]",
            8 => "[BS]",
            10 => "[LF]",
            12 => "[FF]",
            13 => "[CR]",
            16 => "[WAK]",
            21 => "[NAK]",
            27 => "[ESC]",
            28 => "[FS]",
            29 => "[GS]",
            32..=126 => {
                s.push(*b as char);
                continue;
            }
            _ => {
                s.push_str(&format!("[{b}]"));
                continue;
            }
        };
        s.push_str(token)
    }
    s
}

pub fn string_is_ini(s: &str) -> bool {
    s.contains('[') && s.contains(']') && s.contains('=')
}
pub fn string_is_xml(s: &str) -> bool {
    s.contains('<') && s.contains('>')
}
pub fn string_is_json_object(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('{') && t.ends_with('}')
}
pub fn string_is_json_array(s: &str) -> bool {
    let t = s.trim();
    t.starts_with('[') && t.ends_with(']')
}
pub fn string_is_json(s: &str) -> bool {
    string_is_json_object(s) || string_is_json_array(s)
}
pub fn string_is_a_file(s: &str) -> bool {
    !s.is_empty()
        && !string_is_xml(s)
        && !string_is_ini(s)
        && !string_is_json(s)
        && s.chars().count() < 255
}
pub fn str_is_ip(s: &str) -> bool {
    let p: Vec<_> = s.split('.').collect();
    p.len() == 4
        && p.iter().all(|x| {
            !x.is_empty()
                && x.bytes().all(|b| b.is_ascii_digit())
                && x.parse::<u16>().map(|n| n < 256).unwrap_or(false)
        })
}
pub fn string_is_pdf(s: &str) -> bool {
    s.contains("%PDF-")
}
pub fn stream_is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF-")
}
pub fn parse_nome_arquivo(input: &str) -> (String, String, String) {
    let p = Path::new(input);
    let dir = p.parent().and_then(Path::to_str).unwrap_or("").to_string();
    let name = p
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_string();
    let ext = p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_string();
    (dir, name, ext)
}
pub fn definir_nome_arquivo(path: &str, default_name: &str, extension: &str) -> String {
    let mut p = PathBuf::from(path);
    if p.file_name().is_none() {
        p.push(default_name)
    }
    if p.extension().is_none() && !extension.is_empty() {
        p.set_extension(extension.trim_start_matches('.'));
    }
    p.to_string_lossy().into_owned()
}
pub fn file_to_bytes(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    fs::read(path)
}
pub fn set_global_environment(name: &str, value: &str) -> bool {
    std::env::set_var(name, value);
    true
}
pub fn carregar_arquivo(path: impl AsRef<Path>) -> std::io::Result<String> {
    fs::read_to_string(path)
}
pub fn files_exists_mask(root: impl AsRef<Path>, pattern: &str) -> bool {
    find_files(root, pattern, false)
        .map(|x| !x.is_empty())
        .unwrap_or(false)
}
pub fn file_age_acbr(path: impl AsRef<Path>) -> Option<f64> {
    let d = fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?;
    Some(25569.0 + d.as_secs_f64() / 86400.0)
}
pub fn files_exists(path: impl AsRef<Path>) -> bool {
    path.as_ref().exists()
}
pub fn path_with_delim(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if path.ends_with('/') || path.ends_with('\\') {
        path.to_string()
    } else {
        format!("{path}{}", std::path::MAIN_SEPARATOR)
    }
}
pub fn path_without_delim(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).to_string()
}
pub fn string_is_ini_or_file(s: &str) -> bool {
    string_is_ini(s) || string_is_a_file(s)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wildcard_and_file_ops() {
        let dir = std::env::temp_dir().join(format!("acbr-util-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("one.txt"), b"x").unwrap();
        std::fs::write(dir.join("two.xml"), b"y").unwrap();
        assert_eq!(find_files(&dir, "*.txt", false).unwrap().len(), 1);
        assert_eq!(delete_files(&dir, "*.txt").unwrap(), 1);
        assert!(try_delete_file(dir.join("missing.txt"), 0).is_ok());
        let temporary = dir.join("delete.txt");
        std::fs::write(&temporary, b"x").unwrap();
        try_delete_file(&temporary, 100).unwrap();
        assert!(!temporary.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn zlib_roundtrip() {
        let raw = b"ACBr cross-platform compression";
        let compressed = zip(raw).unwrap();
        assert!(compressed.len() > raw.len() / 2);
        assert_eq!(unzip(&compressed).unwrap(), raw);
        let gz = gzip(raw).unwrap();
        assert_eq!(gunzip_with_limit(&gz, 1024).unwrap(), raw);
        assert!(gunzip_with_limit(&gz, 4).is_err());
    }
    #[test]
    fn checks_and_versions() {
        assert_eq!(compare_versions("1.10", "1.2", '.'), 1.0);
        assert_eq!(compare_versions("1.2.0", "1.2", '.'), 0.0);
        assert!(str_is_ip("192.168.1.255"));
        assert!(!str_is_ip("256.1.1.1"));
        assert!(string_is_json(" {\"x\":1} "));
        assert!(stream_is_pdf(b"%PDF-1.7"));
    }
    #[test]
    fn checksums_and_paths() {
        assert_eq!(soma_ascii(b"ABC"), 198);
        assert_eq!(string_crc_ccitt(b"123456789", 0x1D0F, 0x1021), 0xE5CC);
        assert_eq!(
            parse_nome_arquivo("a/b.txt"),
            ("a".into(), "b".into(), "txt".into())
        );
        assert_eq!(
            path_with_delim("/tmp"),
            format!("/tmp{}", std::path::MAIN_SEPARATOR)
        );
        assert_eq!(str_crypt(&str_crypt(b"abc", b"k"), b"k"), b"abc");
    }
}

/// ACBr's ZLib-compressed byte payload.
pub fn zip(input: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(input)?;
    encoder.finish()
}
/// Decompresses the ZLib byte payload used by `ACBrCompress.DeCompress`.
pub fn unzip(input: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut decoder = flate2::read::ZlibDecoder::new(input);
    let mut output = Vec::new();
    decoder.read_to_end(&mut output)?;
    Ok(output)
}
/// GZip-compresses bytes (RFC 1952), as used in `NFeDistribuicaoDFe` `docZip`.
pub fn gzip(input: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::Write;
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(input)?;
    encoder.finish()
}
/// Decompresses GZip bytes (RFC 1952) up to `max_bytes`, rejecting oversized payloads.
pub fn gunzip_with_limit(input: &[u8], max_bytes: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let decoder = flate2::read::GzDecoder::new(input);
    let mut output = Vec::new();
    decoder
        .take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut output)?;
    if output.len() > max_bytes {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "gzip payload exceeds limit",
        ));
    }
    Ok(output)
}
/// Uses the argument as a path when it names an existing file, otherwise returns the input.
pub fn ler_arquivo_ou_string(input: &str) -> std::io::Result<String> {
    if Path::new(input).is_file() {
        fs::read_to_string(input)
    } else {
        Ok(input.to_string())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindFileSortType {
    None,
    DateTime,
    FileName,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FindFileSortDirection {
    None,
    Ascending,
    Descending,
}
pub fn find_files_sorted(
    root: impl AsRef<Path>,
    pattern: &str,
    recursive: bool,
    sort: FindFileSortType,
    direction: FindFileSortDirection,
) -> std::io::Result<Vec<PathBuf>> {
    let mut files = find_files(root, pattern, recursive)?;
    match sort {
        FindFileSortType::None => {}
        FindFileSortType::FileName => files.sort_by_key(|p| {
            p.file_name()
                .map(|x| x.to_string_lossy().to_ascii_lowercase())
        }),
        FindFileSortType::DateTime => {
            files.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
        }
    }
    if direction == FindFileSortDirection::Descending {
        files.reverse()
    }
    Ok(files)
}
pub fn ler_ini_arquivo_ou_string(input: &str) -> std::io::Result<String> {
    if string_is_ini(input) {
        Ok(string_to_binary_string(input))
    } else if string_is_a_file(input) {
        carregar_arquivo(input)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "texto INI/caminho inválido",
        ))
    }
}
pub fn string_to_binary_string(input: &str) -> String {
    let b = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if i + 3 < b.len() && b[i] == b'\\' && b[i + 1] == b'x' {
            if let Ok(hex) = core::str::from_utf8(&b[i + 2..i + 4]) {
                if let Ok(n) = u8::from_str_radix(hex, 16) {
                    out.push(n);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn wildcard_match(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.as_bytes(), name.as_bytes());
    let (mut i, mut j, mut star, mut retry) = (0, 0, None, 0);
    while j < n.len() {
        if i < p.len() && (p[i] == b'?' || p[i].eq_ignore_ascii_case(&n[j])) {
            i += 1;
            j += 1
        } else if i < p.len() && p[i] == b'*' {
            star = Some(i);
            i += 1;
            retry = j
        } else if let Some(star_i) = star {
            i = star_i + 1;
            retry += 1;
            j = retry
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == b'*' {
        i += 1
    }
    i == p.len()
}
pub fn find_files(
    root: impl AsRef<Path>,
    pattern: &str,
    recursive: bool,
) -> std::io::Result<Vec<PathBuf>> {
    fn walk(dir: &Path, pat: &str, recursive: bool, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if entry
                    .file_name()
                    .to_str()
                    .map(|s| wildcard_match(pat, s))
                    .unwrap_or(false)
                {
                    out.push(path)
                }
            } else if recursive && path.is_dir() {
                walk(&path, pat, true, out)?
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root.as_ref(), pattern, recursive, &mut out)?;
    out.sort();
    Ok(out)
}
pub fn find_subdirectories(root: impl AsRef<Path>) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(root)? {
        let p = entry?.path();
        if p.is_dir() {
            out.push(p)
        }
    }
    out.sort();
    Ok(out)
}
/// Repete a exclusão durante `wait_time_ms`, como `TryDeleteFile`.
/// Arquivo inexistente é considerado sucesso.
pub fn try_delete_file(path: impl AsRef<Path>, wait_time_ms: u64) -> std::io::Result<()> {
    use std::time::{Duration, Instant};
    let path = path.as_ref();
    if path.as_os_str().is_empty() || !path.exists() {
        return Ok(());
    }
    let deadline = Instant::now() + Duration::from_millis(wait_time_ms);
    loop {
        match fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                if Instant::now() >= deadline {
                    return Err(error);
                }
                std::thread::sleep(
                    Duration::from_millis(100)
                        .min(deadline.saturating_duration_since(Instant::now())),
                );
            }
        }
    }
}

pub fn delete_files(root: impl AsRef<Path>, pattern: &str) -> std::io::Result<usize> {
    let files = find_files(root, pattern, false)?;
    let mut n = 0;
    for path in files {
        fs::remove_file(path)?;
        n += 1
    }
    Ok(n)
}
pub fn copy_files_to_dir(
    root: impl AsRef<Path>,
    pattern: &str,
    destination: impl AsRef<Path>,
) -> std::io::Result<usize> {
    fs::create_dir_all(destination.as_ref())?;
    let files = find_files(root, pattern, false)?;
    for path in &files {
        let target = destination
            .as_ref()
            .join(path.file_name().unwrap_or_default());
        fs::copy(path, target)?;
    }
    Ok(files.len())
}
pub fn flush_file_to_disk(path: impl AsRef<Path>) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?
        .sync_all()
}
pub fn flush_to_disk(path: impl AsRef<Path>) -> std::io::Result<()> {
    flush_file_to_disk(path)
}
pub fn run_command(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
    std::process::Command::new(program).args(args).output()
}
pub fn open_url(url: &str) -> std::io::Result<std::process::Child> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()
    }
}
