//! Üretilen Sintral (.sin) eksiltme turlarını tek may sırasında toplar.
//! Seçilen klasör izlenir; yalnızca Böl ile verilen tur sayısı ve en büyük kırma
//! birebir tutuyorsa dosya değiştirilir. Asıl dosyalar `.orijinal` olarak saklanır.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, SystemTime};

const NOTHING: &str = "eslesen-tur-yok";

#[derive(Clone, Default)]
pub struct Settings {
    pub enabled: bool,
    pub folder: String,
    pub rounds: u32,
    pub width: u32,
}

fn settings_path() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("sira_topla.txt")
}

pub fn load_settings() -> Settings {
    let text = std::fs::read_to_string(settings_path()).unwrap_or_default();
    let mut l = text.lines();
    Settings {
        enabled: l.next() == Some("1"),
        folder: l.next().unwrap_or("").to_string(),
        rounds: l.next().and_then(|v| v.parse().ok()).unwrap_or(0),
        width: l.next().and_then(|v| v.parse().ok()).unwrap_or(0),
    }
}

pub fn save_settings(s: &Settings) {
    let text = format!("{}\n{}\n{}\n{}\n", u8::from(s.enabled), s.folder, s.rounds, s.width);
    if let Err(e) = std::fs::write(settings_path(), text) {
        eprintln!("sira_topla.txt yazılamadı: {e}");
    }
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).ok()?.modified().ok()
}

/// Yazılması bitmiş (en az 3 saniyedir değişmeyen) dosya.
fn settled(t: SystemTime) -> bool {
    t.elapsed().is_ok_and(|d| d >= Duration::from_secs(3))
}

fn collect_sin(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for p in entries.flatten().map(|e| e.path()) {
        if p.is_dir() && depth > 0 {
            collect_sin(&p, depth - 1, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("sin")) {
            out.push(p);
        }
    }
}

fn notify(level: rfd::MessageLevel, msg: String) {
    rfd::MessageDialog::new()
        .set_level(level)
        .set_title("Sıraya toplama")
        .set_description(msg)
        .show();
}

/// Arka plan izleyicisini bir kez başlatır. Yalnızca açıldıktan sonra üretilen dosyalara bakar.
pub fn ensure_watcher() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            let mut since = SystemTime::now();
            let mut seen: HashMap<PathBuf, SystemTime> = HashMap::new();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                let s = load_settings();
                if !s.enabled || s.folder.is_empty() || s.rounds < 2 {
                    since = SystemTime::now();
                    continue;
                }
                let mut files = Vec::new();
                collect_sin(Path::new(&s.folder), 2, &mut files);
                for sin in files {
                    let Some(t) = modified(&sin) else { continue };
                    if t <= since || !settled(t) || seen.get(&sin) == Some(&t) {
                        continue;
                    }
                    let Some(jac) = find_jac(&sin) else { continue };
                    if !modified(&jac).is_some_and(settled) {
                        continue;
                    }
                    let result = merge_files(&sin, &jac, s.rounds as usize, s.width);
                    seen.insert(sin.clone(), modified(&sin).unwrap_or(t));
                    match result {
                        Ok(n) => notify(
                            rfd::MessageLevel::Info,
                            format!("{}\n{n} tur aynı sıraya toplandı.\nMakineden önce Sintral kontrolü yapın.", sin.display()),
                        ),
                        Err(e) if e == NOTHING => {}
                        Err(e) => notify(rfd::MessageLevel::Error, format!("{}\n{e}", sin.display())),
                    }
                }
            }
        });
    });
}

// Dosyalar bayt bayt korunsun diye her bayt tek karakter olarak okunur.
fn read(p: &Path) -> Result<String, String> {
    std::fs::read(p)
        .map(|b| b.iter().map(|&c| c as char).collect())
        .map_err(|e| format!("{} okunamadı: {e}", p.display()))
}

fn bytes(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u32 as u8).collect()
}

fn line_no(l: &str) -> Option<u32> {
    l.split_whitespace().next()?.parse().ok()
}

fn direction(l: &str) -> Option<&str> {
    l.split_whitespace().nth(1).filter(|d| *d == "<<" || *d == ">>")
}

/// `S:a/b/c;` içindeki parçalar.
fn tokens(l: &str) -> Vec<&str> {
    match l.find("S:") {
        Some(i) => l[i + 2..].split(';').next().unwrap_or("").split('/').collect(),
        None => Vec::new(),
    }
}

fn is_symbol(t: &str) -> bool {
    let t = t.strip_prefix("<1->").unwrap_or(t);
    t.starts_with("UVS") || t.starts_with("U^S")
}

fn is_transfer(l: &str) -> bool {
    let t = tokens(l);
    !t.is_empty() && t.iter().all(|t| is_symbol(t)) && !l.contains("Y:=")
}

fn rack(l: &str) -> Option<&str> {
    l.split_whitespace().find(|w| {
        w.len() > 2
            && (w.starts_with("VR") || w.starts_with("VL"))
            && w[2..].chars().all(|c| c.is_ascii_digit())
    })
}

fn is_idle(l: &str) -> bool {
    tokens(l).is_empty() && l.split_whitespace().any(|w| w == "S0")
}

fn ja_value(l: &str) -> Option<u32> {
    let i = l.find("JA1=")?;
    l[i + 4..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

fn jac_symbols(row: &str) -> HashSet<char> {
    row.split('=').next().unwrap_or("").chars().filter(|c| !".()0123456789".contains(*c)).collect()
}

/// `225.252A222.` -> ("225", "252", 'A', "222")
fn simple_segment(seg: &str) -> Option<(&str, &str, char, &str)> {
    let (left, rest) = seg.split_once('.')?;
    let rest = rest.strip_suffix('.')?;
    let i = rest.find(|c: char| !c.is_ascii_digit())?;
    let letter = rest[i..].chars().next()?;
    let right = &rest[i + letter.len_utf8()..];
    let num = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    (num(left) && num(&rest[..i]) && letter.is_ascii_alphabetic() && num(right))
        .then(|| (left, &rest[..i], letter, right))
}

struct Block {
    start: usize,
    end: usize,
    racks: Vec<String>,
}

fn find_blocks(lines: &[&str]) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let first_ja = tokens(lines[i]).first().is_some_and(|t| t.starts_with("<1->U^S"));
        if !(first_ja && is_transfer(lines[i]) && rack(lines[i]).is_some()) {
            i += 1;
            continue;
        }
        let mut end = i;
        while end + 1 < lines.len() && is_transfer(lines[end + 1]) {
            end += 1;
        }
        let racks = lines[i..=end].iter().filter_map(|l| rack(l).map(str::to_string)).collect();
        out.push(Block { start: i, end, racks });
        i = end + 1;
    }
    out
}

/// Her satırın her parçasının okuduğu jakar sırası.
fn trace(lines: &[String], from: usize, to: usize) -> HashMap<usize, Vec<u32>> {
    let mut map = HashMap::new();
    let (mut cur, mut next) = (0u32, 0u32);
    for (i, l) in lines.iter().enumerate().take(to + 1).skip(from) {
        if let Some(v) = ja_value(l) {
            next = v;
            cur = v;
            continue;
        }
        let rows: Vec<u32> = tokens(l)
            .iter()
            .map(|t| {
                if t.starts_with("<1->") {
                    cur = next;
                    next = next.saturating_sub(1);
                }
                cur
            })
            .collect();
        if !rows.is_empty() {
            map.insert(i, rows);
        }
    }
    map
}

fn check_symbols(
    lines: &[String],
    rows: &HashMap<usize, Vec<u32>>,
    jac: &HashMap<u32, String>,
) -> Result<(), String> {
    for (&i, r) in rows {
        for (t, row) in tokens(&lines[i]).iter().zip(r) {
            if !is_symbol(t) {
                continue;
            }
            let t = t.strip_prefix("<1->").unwrap_or(t);
            let have = jac.get(row).map(|d| jac_symbols(d)).ok_or(format!("Jakar sırası {row} yok"))?;
            if t.chars().skip(3).any(|c| c != '-' && !have.contains(&c)) {
                return Err(format!("Sintral satırı {:?} jakar sırası {row} ile uyuşmuyor", line_no(&lines[i])));
            }
        }
    }
    Ok(())
}

fn backup(p: &Path) -> Result<(), String> {
    let mut name = p.as_os_str().to_owned();
    name.push(".orijinal");
    // Her yeni Sintral üretiminde yedek tazelenir.
    std::fs::copy(p, PathBuf::from(name)).map_err(|e| format!("Yedek alınamadı: {e}"))?;
    Ok(())
}

/// Aynı ad, ya da `CMS530.TEST.sin` -> `TEST.jac`.
pub fn find_jac(sin: &Path) -> Option<PathBuf> {
    let same = sin.with_extension("jac");
    if same.exists() {
        return Some(same);
    }
    let stem = sin.file_stem()?.to_str()?;
    let short = stem.split_once(['.', '_'])?.1;
    let p = sin.with_file_name(format!("{short}.jac"));
    p.exists().then_some(p)
}

/// `rounds` tur ve en büyük kırması `width` olan grupları birleştirir; birleştirilen tur sayısını döner.
pub fn merge_files(sin: &Path, jac: &Path, rounds: usize, width: u32) -> Result<usize, String> {
    let text = read(sin)?;
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = text.split(nl).collect();
    let jac_text = read(jac)?;
    let mut jac_rows: HashMap<u32, String> = jac_text
        .lines()
        .filter_map(|l| {
            let (n, d) = l.trim().split_once(' ')?;
            Some((n.parse().ok()?, d.trim().to_string()))
        })
        .collect();

    let blocks = find_blocks(&lines);
    let mut groups: Vec<Vec<&Block>> = Vec::new();
    for b in &blocks {
        match groups.last_mut() {
            Some(g)
                if g.last().is_some_and(|p| {
                    p.racks == b.racks
                        && b.start - p.end <= 3
                        && (p.end + 1..b.start).any(|i| !tokens(lines[i]).is_empty())
                }) =>
            {
                g.push(b)
            }
            _ => groups.push(vec![b]),
        }
    }
    groups.retain(|g| {
        g.len() == rounds
            && g[0].racks.iter().filter_map(|r| r[2..].parse::<u32>().ok()).max() == Some(width)
    });
    if groups.is_empty() {
        return Err(NOTHING.into());
    }

    let owned: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    let mut out = owned.clone();
    let mut new_jac = jac_text.clone();
    let idle_template = lines
        .iter()
        .find(|l| is_idle(l) && direction(l).is_some())
        .ok_or("Boş geçiş (S0) örneği bulunamadı")?
        .to_string();

    // Sondan başa: önceki grupların satır yerleri değişmesin.
    for g in groups.iter().rev() {
        let first = g[0].start;
        let anchor = g[g.len() - 1].end + 1;
        let ja_at = (0..first)
            .rev()
            .find(|&i| ja_value(lines[i]).is_some())
            .ok_or("Turlardan önce JA1= satırı yok")?;
        if anchor >= lines.len() || tokens(lines[anchor]).is_empty() {
            return Err("Son turdan sonra örgü satırı bulunamadı".into());
        }
        for l in &lines[ja_at + 1..=anchor] {
            if ["F:", "REP", " IF ", "GOTO"].iter().any(|k| l.contains(k)) {
                return Err(format!("Satır {:?}: döngü/koşul var, güvenli değil", line_no(l)));
            }
        }
        let rows = trace(&owned, ja_at, anchor);
        check_symbols(&owned, &rows, &jac_rows)?;

        let mut gaps = Vec::new();
        for w in g.windows(2) {
            for i in w[0].end + 1..w[1].start {
                let t = tokens(lines[i]);
                let ok = match t.first() {
                    Some(first) => first.starts_with("<1->"),
                    None => is_idle(lines[i]),
                };
                if !ok {
                    return Err(format!("Satır {:?}: turlar arasında beklenmeyen satır", line_no(lines[i])));
                }
                gaps.push(i);
            }
        }

        // Taşınan örgü sıraları son (dar) ene ayarlanır.
        let after = *rows[&anchor]
            .iter()
            .zip(tokens(lines[anchor]))
            .find(|(_, t)| t.starts_with("<1-><"))
            .ok_or("Son turdan sonraki örgü jakarı bulunamadı")?
            .0;
        let (al, aw, ar) = jac_rows
            .get(&after)
            .and_then(|d| d.split('=').next())
            .and_then(|d| d.split('-').next_back())
            .and_then(simple_segment)
            .map(|(a, b, _, d)| (a.to_string(), b.to_string(), d.to_string()))
            .ok_or("Son en, jakardan okunamadı (desenli sıra)")?;
        for &i in &gaps {
            let Some(r) = rows.get(&i) else { continue };
            for &row in r {
                let data = jac_rows[&row].clone();
                let (body, tail) = data.split_once('=').ok_or("Jakar sırası bozuk")?;
                let segs: Option<Vec<String>> = body
                    .split('-')
                    .map(|s| simple_segment(s).map(|x| format!("{al}.{aw}{}{ar}.", x.2)))
                    .collect();
                let new = format!("{}={tail}", segs.ok_or(format!("Jakar sırası {row} desenli, taşınamaz"))?.join("-"));
                new_jac = new_jac.replace(&format!("{row} {data}"), &format!("{row} {new}"));
                jac_rows.insert(row, new);
            }
        }

        // Yeni sıra: turlar, sonra aradaki örgüler.
        let ja = |row: u32| format!("    0 JA1={row} ");
        let mut part: Vec<String> = Vec::new();
        for (k, b) in g.iter().enumerate() {
            if k > 0 {
                part.push(ja(rows[&b.start][0]));
            }
            part.extend_from_slice(&owned[b.start..=b.end]);
        }
        for &i in &gaps {
            if let Some(r) = rows.get(&i) {
                part.push(ja(r[0]));
            }
            part.push(owned[i].clone());
        }
        let mut last = owned[anchor].clone();
        let needs_step = !tokens(&last)[0].starts_with("<1->");
        part.push(ja(rows[&anchor][0]));
        if needs_step {
            last = last.replacen("S:", "S:<1->", 1);
        }
        part.push(last);

        // Kızak yönü art arda aynı olamaz: araya boş geçiş koy.
        let mut prev: Option<String> =
            owned[..first].iter().rev().find_map(|l| direction(l).map(str::to_string));
        let mut fixed = Vec::new();
        for l in part {
            if let Some(d) = direction(&l).map(str::to_string) {
                if prev.as_deref() == Some(d.as_str()) {
                    let other = if d == ">>" { "<<" } else { ">>" };
                    let old = direction(&idle_template).unwrap_or(">>");
                    fixed.push(idle_template.replacen(old, other, 1));
                }
                prev = Some(d);
            }
            fixed.push(l);
        }
        out.splice(first..=anchor, fixed);
    }

    // Satır numaralarını yenile ve GOTO hedeflerini güncelle.
    let start = groups[0][0].start;
    let mut n = owned[..start].iter().rev().find_map(|l| line_no(l)).ok_or("Satır numarası okunamadı")?;
    let mut map = HashMap::new();
    for l in out.iter_mut().skip(start) {
        let Some(old) = line_no(l) else { continue };
        n += 1;
        let width = l.len() - l.trim_start().len() + old.to_string().len();
        let rest = l[width..].to_string();
        *l = format!("{n:>width$}{rest}");
        if old != 0 {
            map.insert(old, n);
        }
    }
    for l in out.iter_mut() {
        if let Some(i) = l.find("GOTO #") {
            let num: String = l[i + 6..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Some(new) = num.parse().ok().and_then(|v: u32| map.get(&v)) {
                *l = l.replacen(&format!("GOTO #{num}"), &format!("GOTO #{new}"), 1);
            }
        }
    }

    backup(sin)?;
    backup(jac)?;
    std::fs::write(jac, bytes(&new_jac)).map_err(|e| format!("Jakar yazılamadı: {e}"))?;
    std::fs::write(sin, bytes(&out.join(nl))).map_err(|e| format!("Sintral yazılamadı: {e}"))?;
    Ok(groups.iter().map(|g| g.len()).sum())
}
