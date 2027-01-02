//! Kalıp şekline göre renkli sprey (dağınık nokta) deseni ve BMP çıktısı.
//! 1 piksel = 1 ilmek. Kalıp dosyasını ve M1plus'ı değiştirmez.
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions, ViewportCommand};
use stoll_kalip_editoru::math::{evaluate_document_geometry, rows_to_mm, stitches_to_mm};
use stoll_kalip_editoru::model::FormDocument;

#[derive(Default)]
pub struct SpreyDesen {
    pub open: bool,
    ayar: Option<Ayar>,
    tex: Option<TextureHandle>,
    son: Vec<u64>,
    durum: String,
    /// Paletin boyayacağı kutu: 0 zemin, 1-3 renkler, 4 lage
    secili: usize,
    /// Baklava boyama fırçasının rengi
    firca: Option<[u8; 3]>,
    zoom: f32,
    /// Seçili ekose şeridi: 0.. dikey, 100.. yatay
    serit: usize,
    /// Örgü görünümü ve ilmek boy oranı (% , 0 = 90)
    orgu: bool,
    px: Vec<[u8; 3]>,
    genislik: usize,
    boy_orani: u32,
    kay: egui::Vec2,
    /// Geri Al / İleri Al geçmişi ve son kaydedilen durum
    geri: Vec<Ayar>,
    ileri: Vec<Ayar>,
    onceki: Option<Ayar>,
}

#[derive(Clone)]
struct Ayar {
    zemin: [u8; 3],
    renk: [[u8; 3]; 3],
    adet: u32,
    yogunluk: u32,
    yon: u32,
    bas: u32,
    bit: u32,
    tohum: u32,
    /// 0: sprey, 1: lageli baklava
    tip: u32,
    en: u32,
    boy: u32,
    cizgi: u32,
    lage: [u8; 3],
    ara: u32,
    sira: u32,
    zemin_dahil: u32,
    /// 1: lage 1x1 (bir sıra var, bir sıra yok), 0: her sırada
    bir_bir: u32,
    /// Tek tek boyanan baklavalar: (hücre, renk)
    ozel: Vec<((i64, i64), [u8; 3])>,
    ekose: Ekose,
}

/// Ekose: dikey (çözgü) ve yatay (atkı) şeritleri: (kalınlık, renk)
#[derive(Clone)]
struct Ekose {
    dikey: Vec<(u32, [u8; 3])>,
    yatay: Vec<(u32, [u8; 3])>,
    ayni: bool,
    orgu: u32,
    /// Üretimde kullanılacak renk sayısı ve tip
    adet: u32,
    stil: u32,
}

impl Default for Ekose {
    fn default() -> Self {
        let dikey = vec![
            (14, [0x26, 0x0E, 0x74]),
            (2, [0xFF, 0xFF, 0xFF]),
            (6, [0xFF, 0x00, 0x00]),
            (12, [0x00, 0x40, 0x00]),
        ];
        Self {
            yatay: dikey.clone(),
            dikey,
            ayni: true,
            orgu: 1,
            adet: 4,
            stil: 0,
        }
    }
}

impl Default for Ayar {
    fn default() -> Self {
        Self {
            zemin: [255, 255, 255],
            renk: [[200, 30, 30], [30, 80, 200], [20, 140, 70]],
            adet: 1,
            yogunluk: 80,
            yon: 0,
            bas: 0,
            bit: 100,
            tohum: 1,
            tip: 0,
            en: 24,
            boy: 48,
            cizgi: 1,
            lage: [0, 0, 0],
            ara: 4,
            sira: 0,
            zemin_dahil: 1,
            bir_bir: 1,
            ozel: Vec::new(),
            ekose: Ekose::default(),
        }
    }
}

impl Ayar {
    fn sayilar(&self) -> Vec<u32> {
        let rgb = |c: [u8; 3]| u32::from_be_bytes([0, c[0], c[1], c[2]]);
        let mut v = vec![rgb(self.zemin)];
        v.extend(self.renk.iter().map(|&c| rgb(c)));
        v.extend([self.adet, self.yogunluk, self.yon, self.bas, self.bit, self.tohum]);
        v.extend([self.tip, self.en, self.boy, self.cizgi, rgb(self.lage)]);
        v.extend([self.ara, self.sira, self.zemin_dahil, self.bir_bir]);
        for &((i, j), c) in &self.ozel {
            v.extend([(i + 20_000) as u32, (j + 20_000) as u32, rgb(c)]);
        }
        let e = &self.ekose;
        v.extend([u32::MAX, e.ayni as u32, 0, e.orgu]);
        for liste in [&e.dikey, &e.yatay] {
            v.push(liste.len() as u32);
            for &(k, c) in liste.iter() {
                v.extend([k, rgb(c)]);
            }
        }
        v.extend([e.adet, e.stil]);
        v
    }

    fn oku() -> Self {
        let mut v: Vec<u32> = dosya()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| t.split_whitespace().filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        let ek = match v.iter().position(|&n| n == u32::MAX) {
            Some(i) => v.split_off(i),
            None => Vec::new(),
        };
        // Eski kayıt (yalnız sprey, 10 sayı) baklava varsayılanlarıyla tamamlanır.
        if v.len() == 10 {
            v.extend(Self::default().sayilar().into_iter().skip(10));
        }
        if v.len() == 18 {
            v.push(1);
        }
        if v.len() < 19 || (v.len() - 19) % 3 != 0 {
            return Self::default();
        }
        let rgb = |n: u32| {
            let b = n.to_be_bytes();
            [b[1], b[2], b[3]]
        };
        Self {
            zemin: rgb(v[0]),
            renk: [rgb(v[1]), rgb(v[2]), rgb(v[3])],
            adet: v[4].clamp(1, 3),
            yogunluk: v[5].min(100),
            yon: v[6].min(4),
            bas: v[7].min(100),
            bit: v[8].min(100),
            tohum: v[9],
            tip: v[10].min(2),
            ekose: ekose_oku(&ek),
            en: v[11].clamp(4, 200),
            boy: v[12].clamp(4, 400),
            cizgi: v[13].min(2),
            lage: rgb(v[14]),
            ara: v[15].clamp(1, 40),
            sira: v[16].min(1),
            zemin_dahil: v[17].min(1),
            bir_bir: v[18].min(1),
            ozel: v[19..]
                .chunks_exact(3)
                .filter(|t| t[0] >= 15_000) // eski (aynalı) boyamalar atlanır
                .map(|t| ((t[0] as i64 - 20_000, t[1] as i64 - 20_000), rgb(t[2])))
                .collect(),
        }
    }

    fn yaz(&self) {
        if let Some(p) = dosya() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let t: Vec<String> = self.sayilar().iter().map(u32::to_string).collect();
            let _ = std::fs::write(p, t.join(" "));
        }
    }
}

fn ekose_oku(v: &[u32]) -> Ekose {
    let mut it = v.iter().copied().skip(1);
    let mut oku = || -> Option<Ekose> {
        let (ayni, _, orgu) = (it.next()? == 1, it.next()?, it.next()?.min(3));
        let mut liste = || -> Option<Vec<(u32, [u8; 3])>> {
            let n = it.next()?.min(40);
            (0..n)
                .map(|_| {
                    let k = it.next()?.clamp(1, 100);
                    let b = it.next()?.to_be_bytes();
                    Some((k, [b[1], b[2], b[3]]))
                })
                .collect()
        };
        let (dikey, yatay) = (liste()?, liste()?);
        // Eski kayıtta bu iki sayı yoktur
        let adet = it.next().unwrap_or(4).clamp(2, 8);
        let stil = it.next().unwrap_or(0).min(2);
        (!dikey.is_empty() && !yatay.is_empty()).then_some(Ekose {
            dikey,
            yatay,
            ayni,
            orgu,
            adet,
            stil,
        })
    };
    oku().unwrap_or_default()
}

/// Şerit dizisinde `t` konumundaki renk; dizi yansımadan baştan tekrar eder.
fn serit_rengi(l: &[(u32, [u8; 3])], t: i64) -> [u8; 3] {
    let toplam: i64 = l.iter().map(|s| s.0 as i64).sum();
    let mut kalan = t.rem_euclid(toplam.max(1));
    for &(k, c) in l {
        if kalan < k as i64 {
            return c;
        }
        kalan -= k as i64;
    }
    l[0].1
}

/// Soldan ve alttan başlayıp kalıbın tamamına yayılır.
fn ekose_rengi(e: &Ekose, x: usize, y: usize) -> [u8; 3] {
    let yatay = if e.ayni { &e.dikey } else { &e.yatay };
    let dikey_renk = serit_rengi(&e.dikey, x as i64);
    let yatay_renk = serit_rengi(yatay, y as i64);
    let n = x + y;
    let dikey_ustte = match e.orgu {
        0 => n % 2 == 0,
        1 => n % 4 < 2,
        2 => true,
        _ => false,
    };
    if dikey_ustte {
        dikey_renk
    } else {
        yatay_renk
    }
}

/// Seçilen renk sayısı ve tipe göre yeni ekose. 0: serbest, 1: pencere, 2: eşit kareli.
fn ekose_uret(tohum: u32, adet: u32, stil: u32) -> Ekose {
    let r = |i: usize, n: u64| rastgele(i, 7, tohum) % n;
    let mut renkler: Vec<[u8; 3]> = Vec::new();
    for i in 1..2000 {
        let b = PALET[r(i, 32) as usize].to_be_bytes();
        let c = [b[1], b[2], b[3]];
        if !renkler.contains(&c) {
            renkler.push(c);
        }
        if renkler.len() == adet as usize {
            break;
        }
    }
    let n = renkler.len();
    let dikey: Vec<(u32, [u8; 3])> = match stil {
        // Geniş zemin, aralarda her renkten ince tek çizgi
        1 => {
            let zemin = 10 + r(3000, 12) as u32;
            (1..n)
                .flat_map(|i| [(zemin, renkler[0]), (1 + r(3100 + i, 2) as u32, renkler[i])])
                .collect()
        }
        // Bütün renkler eşit kalınlıkta sırayla
        2 => {
            let kalin = 3 + r(3200, 8) as u32;
            renkler.iter().map(|&c| (kalin, c)).collect()
        }
        // Her renk en az bir kez, kalınlıklar karışık
        _ => (0..n + r(3300, 4) as usize)
            .map(|i| {
                let kalin = if r(3400 + i, 3) == 0 {
                    1 + r(3500 + i, 3)
                } else {
                    4 + r(3600 + i, 16)
                };
                (kalin as u32, renkler[i % n])
            })
            .collect(),
    };
    Ekose {
        yatay: dikey.clone(),
        dikey,
        ayni: true,
        orgu: r(3700, 2) as u32,
        adet,
        stil,
    }
}

/// Geleneksel İskoç ekoseleri (yaklaşık oranlar). Yarım "sett" verilir, geri dönüşü eklenir.
fn klasik_ekose(yarim: &[(u32, u32)]) -> Ekose {
    let dikey: Vec<(u32, [u8; 3])> = yarim
        .iter()
        .chain(yarim[1..yarim.len() - 1].iter().rev())
        .map(|&(k, n)| {
            let b = n.to_be_bytes();
            (k, [b[1], b[2], b[3]])
        })
        .collect();
    let mut renkler: Vec<u32> = yarim.iter().map(|s| s.1).collect();
    renkler.sort_unstable();
    renkler.dedup();
    Ekose {
        yatay: dikey.clone(),
        dikey,
        ayni: true,
        orgu: 1,
        adet: (renkler.len() as u32).clamp(2, 8),
        stil: 0,
    }
}

const LACIVERT: u32 = 0x260E74;
const SIYAH: u32 = 0x000000;
const YESIL: u32 = 0x004000;
const KIRMIZI: u32 = 0xFF0000;
const SARI: u32 = 0xEEEE00;
const BEYAZ: u32 = 0xFFFFFF;

const BLACK_WATCH: [(u32, u32); 9] = [
    (12, LACIVERT), (2, SIYAH), (2, LACIVERT), (2, SIYAH), (2, LACIVERT),
    (12, SIYAH), (12, YESIL), (3, SIYAH), (12, YESIL),
];

const ROYAL_STEWART: [(u32, u32); 12] = [
    (24, KIRMIZI), (4, LACIVERT), (6, SIYAH), (1, SARI), (1, SIYAH), (1, BEYAZ),
    (1, SIYAH), (8, YESIL), (4, KIRMIZI), (1, SIYAH), (2, KIRMIZI), (2, BEYAZ),
];

fn ekose_ui(ui: &mut egui::Ui, a: &mut Ayar, secili: &mut usize) {
    let (mut adet, mut stil) = (a.ekose.adet, a.ekose.stil);
    sayi(ui, "Renk sayısı", &mut adet, 2, 8);
    let stiller = ["Serbest", "Pencere (ince çizgili)", "Eşit kareli"];
    egui::ComboBox::from_label("Ekose tipi")
        .selected_text(stiller[stil as usize])
        .show_ui(ui, |ui| {
            for (i, ad) in stiller.iter().enumerate() {
                ui.selectable_value(&mut stil, i as u32, *ad);
            }
        });
    let degisti = (adet, stil) != (a.ekose.adet, a.ekose.stil);
    // Renk sayısı ya da tip değişince hemen yeniden üretilir
    if ui.button("🎲 Rastgele Ekose Üret").clicked() || degisti {
        a.tohum = a.tohum.wrapping_add(1);
        a.ekose = ekose_uret(a.tohum, adet, stil);
        *secili = 0;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Klasik:");
        if ui.button("Black Watch").clicked() {
            a.ekose = klasik_ekose(&BLACK_WATCH);
            *secili = 0;
        }
        if ui.button("Royal Stewart").clicked() {
            a.ekose = klasik_ekose(&ROYAL_STEWART);
            *secili = 0;
        }
    });
    let e = &mut a.ekose;
    if ui.checkbox(&mut e.ayni, "Yatay = dikey şeritler").changed() && !e.ayni {
        e.yatay = e.dikey.clone();
    }
    let orgular = ["1x1 dama", "2/2 dimi (orijinal ekose)", "Dikey üstte", "Yatay üstte"];
    egui::ComboBox::from_label("Kesişim")
        .selected_text(orgular[e.orgu as usize])
        .show_ui(ui, |ui| {
            for (i, ad) in orgular.iter().enumerate() {
                ui.selectable_value(&mut e.orgu, i as u32, *ad);
            }
        });
    let sayisi = if e.ayni { 1 } else { 2 };
    for (no, ad) in ["Dikey şeritler (eni)", "Yatay şeritler (boyu)"].into_iter().enumerate().take(sayisi) {
        ui.strong(if sayisi == 1 { "Şeritler" } else { ad });
        let l = if no == 0 { &mut e.dikey } else { &mut e.yatay };
        let mut sil = None;
        for (i, s) in l.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if kare(ui, s.1, *secili == no * 100 + i).clicked() {
                    *secili = no * 100 + i;
                }
                sayi(ui, "", &mut s.0, 1, 100);
                if ui.small_button("✖").clicked() {
                    sil = Some(i);
                }
            });
        }
        if let Some(i) = sil.filter(|_| l.len() > 1) {
            l.remove(i);
        }
        if l.len() < 40 && ui.button("+ Şerit ekle").clicked() {
            l.push(l[l.len() - 1]);
            *secili = no * 100 + l.len() - 1;
        }
    }
    ui.label("Seçili şeridin rengi:");
    let (liste, i) = if *secili >= 100 && !e.ayni {
        (&mut e.yatay, *secili - 100)
    } else {
        (&mut e.dikey, *secili % 100)
    };
    let i = i.min(liste.len() - 1);
    egui::Grid::new("ekose_palet").spacing([4.0, 2.0]).show(ui, |ui| {
        for (n, &p) in PALET.iter().enumerate() {
            let b = p.to_be_bytes();
            let c = [b[1], b[2], b[3]];
            if kare(ui, c, liste[i].1 == c).clicked() {
                liste[i].1 = c;
            }
            if n % 4 == 3 {
                ui.end_row();
            }
        }
    });
}

fn dosya() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(std::path::PathBuf::from(base).join("StollKalipEditoru").join("sprey.txt"))
}

/// Ana kesimin iğne x sıra maskesi (satır 0 = alt).
fn maske(doc: &FormDocument) -> Option<(usize, usize, Vec<bool>)> {
    let geo = evaluate_document_geometry(doc);
    let el = geo.elements.first()?;
    let mut poly = el.left_polyline.clone();
    poly.extend(el.right_polyline.iter().rev().cloned());
    if poly.len() < 3 {
        return None;
    }
    let sx = stitches_to_mm(1000, &doc.header) / 1000.0;
    let sy = rows_to_mm(1000, &doc.header) / 1000.0;
    let min_x = poly.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    let max_x = poly.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    let min_y = poly.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let max_y = poly.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let w = ((max_x - min_x) / sx).round() as usize;
    let h = ((max_y - min_y) / sy).round() as usize;
    if w == 0 || h == 0 || w > 4000 || h > 8000 {
        return None;
    }
    let mut m = vec![false; w * h];
    for row in 0..h {
        let y = min_y + (row as f64 + 0.5) * sy;
        let mut xs: Vec<f64> = (0..poly.len())
            .filter_map(|i| {
                let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
                ((a.y <= y) != (b.y <= y)).then(|| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x))
            })
            .collect();
        xs.sort_by(f64::total_cmp);
        for ic in xs.chunks_exact(2) {
            for col in 0..w {
                let x = min_x + (col as f64 + 0.5) * sx;
                if x >= ic[0] && x <= ic[1] {
                    m[row * w + col] = true;
                }
            }
        }
    }
    Some((w, h, m))
}

/// Çizgilenme yapmayan karıştırma (splitmix64).
fn rastgele(x: usize, y: usize, t: u32) -> u64 {
    let mut z = ((x as u64) << 40 ^ (y as u64) << 16 ^ t as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Yatayda ortaya aynalanmış, dikeyde ilk sıradan başlayan u, v ve bölen (yalnız tam sayı).
fn uvd(a: &Ayar, x: usize, y: usize, w: usize, _h: usize) -> (i64, i64, i64) {
    let (en, boy) = (a.en as i64, a.boy as i64);
    // Yarım ilmek biriminde yatayda ortaya uzaklık, dikeyde ilk sıradan başlangıç
    let dx = (2 * x as i64 + 1 - w as i64).abs();
    let dy = 2 * y as i64 + 1;
    (dx * boy + dy * en, dx * boy - dy * en, 2 * en * boy)
}
/// Baklavanın kendi (aynalanmamış) numarası: yalnız tıklanan boyansın diye.
fn hucre(a: &Ayar, x: usize, y: usize, w: usize, h: usize) -> (i64, i64) {
    let (u, v, d) = uvd(a, x, y, w, h);
    let (mut i, mut j) = (u.div_euclid(d), v.div_euclid(d));
    if 2 * x + 1 < w {
        (i, j) = (-j - 1, -i - 1);
    }
    (i, j)
}

/// Bir baklavanın rengi: tek tek boyandıysa o, yoksa sıradaki renk.
fn hucre_rengi(a: &Ayar, i: i64, j: i64) -> [u8; 3] {
    // 0: yatay sıralar, 1: dikey sütunlar (orta baklava her ikisinde 0)
    let no = if a.sira == 0 {
        (i - j - 1).abs()
    } else {
        (i + j + 1).abs()
    };
    let adet = a.adet as i64;
    let k = no % (adet + a.zemin_dahil as i64);
    if k < adet {
        a.renk[k as usize]
    } else {
        a.zemin
    }
}

/// Lageli baklava. Orta baklava kalıbın tam ortasındadır; desen ortadan iki yana
/// ve yukarı/aşağı aynalanır. Yalnız tam sayı hesabı: yuvarlama simetriyi bozamaz.
fn baklava(a: &Ayar, x: usize, y: usize, w: usize, h: usize) -> [u8; 3] {
    let (en, boy) = (a.en as i64, a.boy as i64);
    let (u, v, d) = uvd(a, x, y, w, h);
    // Çizgi kalınlığı: kopmadan tek ilmek
    let yari = en.max(boy);
    let kay = if a.cizgi == 2 { a.ara as i64 * boy } else { 0 };
    let uzerinde = |t: i64| ((t.rem_euclid(d) - d / 2).abs() - kay).abs() <= yari;
    // 1x1: sıra sıra atlanır (kalıbın altından sayılır)
    let lage_sirasi = a.bir_bir == 0 || y % 2 == 0;
    if a.cizgi > 0 && lage_sirasi && (uzerinde(u) || uzerinde(v)) {
        return a.lage;
    }
    let (i, j) = (u.div_euclid(d), v.div_euclid(d));
    if !a.ozel.is_empty() {
        let k = hucre(a, x, y, w, h);
        if let Some(&(_, c)) = a.ozel.iter().find(|o| o.0 == k) {
            return c;
        }
    }
    hucre_rengi(a, i, j)
}

fn uret(a: &Ayar, w: usize, h: usize, m: &[bool]) -> Vec<[u8; 3]> {
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if a.tip == 2 {
                return if m[i] { ekose_rengi(&a.ekose, x, y) } else { a.zemin };
            }
            if a.tip == 1 {
                return if m[i] { baklava(a, x, y, w, h) } else { a.zemin };
            }
            let fx = x as f64 / (w.max(2) - 1) as f64;
            let fy = y as f64 / (h.max(2) - 1) as f64;
            // 0: alttan üste, 1: üstten alta, 2: soldan sağa, 3: sağdan sola
            // 0-3: dört yönlü geçiş, 4: bütün alana eşit sprey.
            let p = if a.yon == 4 {
                a.yogunluk as f64 / 100.0
            } else {
                let t = [fy, 1.0 - fy, fx, 1.0 - fx][a.yon as usize];
                let (b, s) = (a.bas as f64 / 100.0, a.bit as f64 / 100.0);
                let gecis = ((t - b) / (s - b).max(0.01)).clamp(0.0, 1.0);
                (1.0 - gecis) * a.yogunluk as f64 / 100.0
            };
            let r = rastgele(x, y, a.tohum);
            if m[i] && ((r % 10_000) as f64) < p * 10_000.0 {
                a.renk[((r >> 32) % a.adet as u64) as usize]
            } else {
                a.zemin
            }
        })
        .collect()
}

/// İlmek arası: ipliğin hafif gölgesi; koyu renkte hafif açığı.
fn ilmek_arasi(c: [u8; 3]) -> Color32 {
    let parlaklik = (c[0] as u32 * 30 + c[1] as u32 * 59 + c[2] as u32 * 11) / 100;
    let ton = |v: u8| {
        if parlaklik < 70 {
            v.saturating_add(50)
        } else {
            (v as u16 * 8 / 10) as u8
        }
    };
    Color32::from_rgb(ton(c[0]), ton(c[1]), ton(c[2]))
}

/// Görünen ilmekleri vektör olarak çizer: her yakınlıkta net, renkler desenle aynı.
fn orgu_ciz(painter: &egui::Painter, resim: egui::Rect, w: usize, px: &[[u8; 3]]) {
    let h = px.len() / w;
    let (sw, sh) = (resim.width() / w as f32, resim.height() / h as f32);
    let gorunen = painter.clip_rect();
    let ilk = |a: f32, adim: f32| (a / adim).floor().max(0.0) as usize;
    let x0 = ilk(gorunen.left() - resim.left(), sw);
    let x1 = (ilk(gorunen.right() - resim.left(), sw) + 1).min(w);
    let y0 = ilk(gorunen.top() - resim.top(), sh);
    let y1 = (ilk(gorunen.bottom() - resim.top(), sh) + 1).min(h);
    // Sol bacak (ilmek içi oranlar); sağ bacak bunun aynası
    // Bacaklar hücreden taşar ve alt sırayla bindirir: arada boşluk kalmaz
    const BACAK: [(f32, f32); 6] = [
        (-0.02, 0.00),
        (0.30, -0.16),
        (0.52, 0.42),
        (0.52, 1.12),
        (0.30, 1.18),
        (-0.02, 0.52),
    ];
    // Önce bütün zeminler: sonradan çizilen zemin alttaki ilmeği kesmesin
    for satir in y0..y1 {
        for i in x0..x1 {
            let c = px[(h - 1 - satir) * w + i];
            let hucre = egui::Rect::from_min_size(
                egui::pos2(resim.left() + i as f32 * sw, resim.top() + satir as f32 * sh),
                egui::vec2(sw, sh),
            );
            painter.rect_filled(hucre, 0.0, ilmek_arasi(c));
        }
    }
    for satir in y0..y1 {
        // px satır 0 altta
        let sira = &px[(h - 1 - satir) * w..][..w];
        let y = resim.top() + satir as f32 * sh;
        for (i, &c) in sira.iter().enumerate().take(x1).skip(x0) {
            let x = resim.left() + i as f32 * sw;
            let iplik = Color32::from_rgb(c[0], c[1], c[2]);
            let sol = BACAK.iter().map(|&(u, v)| egui::pos2(x + u * sw, y + v * sh));
            let sag = BACAK
                .iter()
                .rev()
                .map(|&(u, v)| egui::pos2(x + (1.0 - u) * sw, y + v * sh));
            for nokta in [sol.collect::<Vec<_>>(), sag.collect()] {
                let kenar = egui::Stroke::new((sw * 0.06).min(1.5), ilmek_arasi(c));
                painter.add(egui::Shape::convex_polygon(nokta, iplik, kenar));
            }
        }
    }
}

fn bmp(w: usize, h: usize, px: &[[u8; 3]]) -> Vec<u8> {
    let stride = (w * 3 + 3) & !3;
    let size = 54 + stride * h;
    let mut o = b"BM".to_vec();
    for v in [size as u32, 0, 54, 40, w as u32, h as u32] {
        o.extend(v.to_le_bytes());
    }
    o.extend(1u16.to_le_bytes());
    o.extend(24u16.to_le_bytes());
    for v in [0u32, (stride * h) as u32, 2835, 2835, 0, 0] {
        o.extend(v.to_le_bytes());
    }
    // 24-bit BMP satırları alttan üste yazılır ve 4 bayta hizalanır.
    for row in px.chunks(w).rev() {
        for c in row {
            o.extend([c[2], c[1], c[0]]);
        }
        o.resize(o.len() + stride - w * 3, 0);
    }
    o
}

/// Desen paleti (4 sütun x 8 sıra).
const PALET: [u32; 32] = [
    0xFFFFFF, 0x4C4C4C, 0x0000FF, 0x00FF53, 0xA84700, 0xEE00EE, 0xFF0000, 0xF09600,
    0x8E8E00, 0x40ECFF, 0xEEEE00, 0xBD00BD, 0x99FF99, 0x979797, 0x7A0088, 0xA20065,
    0x706772, 0x570046, 0x260E74, 0x508C4E, 0x952D44, 0xC52194, 0x6A6AFF, 0xFF6D15,
    0xE8E8D5, 0x800040, 0x7A7B85, 0x575154, 0x004000, 0x004080, 0xF9DC86, 0xB3CCC7,
];

fn kare(ui: &mut egui::Ui, c: [u8; 3], secili: bool) -> egui::Response {
    let (r, yanit) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    let p = ui.painter();
    p.rect_filled(r.shrink(2.0), 0.0, Color32::from_rgb(c[0], c[1], c[2]));
    let (kalin, renk) = if secili {
        (3.0_f32, Color32::from_rgb(255, 140, 0))
    } else {
        (1.0, Color32::from_rgb(60, 90, 170))
    };
    p.rect_stroke(r.shrink(1.0), 0.0, egui::Stroke::new(kalin, renk), egui::StrokeKind::Inside);
    yanit
}

/// Üstte kullanılan renkler (boyanacak olanı seç), altta palet.
fn renk_secimi(ui: &mut egui::Ui, a: &mut Ayar, secili: &mut usize, firca: &mut [u8; 3]) {
    if *secili == 5 && a.tip != 1 {
        *secili = 0;
    }
    let adet = a.adet as usize;
    let lage_var = a.tip == 1 && a.cizgi > 0;
    if (1..=3).contains(secili) && *secili > adet || *secili == 4 && !lage_var {
        *secili = 0;
    }
    ui.horizontal_wrapped(|ui| {
        let mut kutu = |ui: &mut egui::Ui, no: usize, ad: &str, c: [u8; 3]| {
            ui.label(ad);
            if kare(ui, c, *secili == no).clicked() {
                *secili = no;
            }
        };
        kutu(ui, 0, "Zemin", a.zemin);
        for i in 0..adet {
            kutu(ui, i + 1, &(i + 1).to_string(), a.renk[i]);
        }
        if lage_var {
            kutu(ui, 4, "Lage", a.lage);
        }
        if a.tip == 1 {
            kutu(ui, 5, "Boya", *firca);
        }
    });
    let hedef = match *secili {
        5 => firca,
        0 => &mut a.zemin,
        4 => &mut a.lage,
        n => &mut a.renk[n - 1],
    };
    egui::Grid::new("sprey_palet").spacing([4.0, 2.0]).show(ui, |ui| {
        for (i, &n) in PALET.iter().enumerate() {
            let b = n.to_be_bytes();
            let c = [b[1], b[2], b[3]];
            if kare(ui, c, *hedef == c).clicked() {
                *hedef = c;
            }
            if i % 4 == 3 {
                ui.end_row();
            }
        }
    });
    if !a.ozel.is_empty() && ui.button("Tek tek boyananları sıfırla").clicked() {
        a.ozel.clear();
    }
}

/// NumericUpDown: − / yazılabilir sayı / +. Butonu basılı tutunca sürekli sayar.
fn sayi(ui: &mut egui::Ui, ad: &str, deger: &mut u32, alt: u32, ust: u32) {
    ui.horizontal(|ui| {
        let tus = |ui: &mut egui::Ui, yazi: &str| {
            let r = ui.add_sized(
                [24.0, 20.0],
                egui::Button::new(yazi).sense(egui::Sense::click_and_drag()),
            );
            if !r.is_pointer_button_down_on() {
                return false; // bırakma anında ikinci kez sayma
            }
            // İlk basışta bir adım, 0,4 sn sonra saniyede ~15 adım
            let (simdi, basildi, onceki) = ui.input(|i| {
                let bas = i.pointer.press_start_time().unwrap_or(i.time);
                (i.time, bas, i.time - i.stable_dt as f64)
            });
            ui.ctx().request_repaint();
            let sayac = |t: f64| ((t - basildi - 0.4).max(0.0) * 15.0).floor();
            ui.input(|i| i.pointer.primary_pressed()) || sayac(simdi) > sayac(onceki)
        };
        if tus(ui, "−") {
            *deger = deger.saturating_sub(1).max(alt);
        }
        ui.add_sized([52.0, 20.0], egui::DragValue::new(deger).range(alt..=ust));
        if tus(ui, "+") {
            *deger = (*deger + 1).min(ust);
        }
        ui.label(ad);
    });
}

impl SpreyDesen {
    pub fn show(&mut self, ctx: &Context, doc: &FormDocument) {
        if !self.open {
            return;
        }
        let id = egui::ViewportId::from_hash_of("sprey_desen");
        let builder = egui::ViewportBuilder::default()
            .with_title("Sprey Desen")
            .with_inner_size([760.0, 720.0]);
        ctx.show_viewport_immediate(id, builder, |vp, _| {
            egui::CentralPanel::default().show(vp, |ui| self.govde(ui, doc));
            if vp.input(|i| i.viewport().close_requested()) {
                vp.send_viewport_cmd(ViewportCommand::CancelClose);
                self.open = false;
                if let Some(a) = &self.ayar {
                    a.yaz();
                }
            }
        });
    }

    /// Tekerlek: büyüt/küçült (imlecin olduğu yere). Sürükle: taşı. Çift tık: sığdır.
    fn on_izleme(&mut self, ui: &mut egui::Ui, tex: egui::TextureId, boyut: egui::Vec2,
        olcu: egui::Vec2,
    ) -> Option<egui::Vec2> {
        let mut carpan = 1.0_f32;
        ui.horizontal(|ui| {
            if ui.button("➖").clicked() {
                carpan = 0.8;
            }
            if ui.button("➕").clicked() {
                carpan = 1.25;
            }
            if ui.button("Sığdır").clicked() {
                self.zoom = 0.0;
            }
            ui.label("Tekerlek: zoom, sürükle: taşı, tıkla: baklavayı boya");
        });
        let (alan, yanit) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        if self.zoom <= 0.0 {
            self.zoom = 1.0;
            self.kay = egui::Vec2::ZERO;
        }
        let mut odak = alan.center();
        if let Some(p) = yanit.hover_pos() {
            let teker = ui.input(|i| i.raw_scroll_delta.y);
            let ctrl = ui.input(|i| i.zoom_delta());
            let c = (teker * 0.004).exp() * ctrl;
            if c != 1.0 {
                carpan = c;
                odak = p;
            }
        }
        let yeni = (self.zoom * carpan).clamp(0.2, 60.0);
        let oran = yeni / self.zoom;
        // Odak noktasının altındaki ilmek yerinde kalır
        let fark = odak - alan.center();
        self.kay = fark - (fark - self.kay) * oran + yanit.drag_delta();
        self.zoom = yeni;
        let sigdir = (alan.width() / olcu.x).min(alan.height() / olcu.y);
        let resim = egui::Rect::from_center_size(alan.center() + self.kay, boyut * sigdir * yeni);
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let painter = ui.painter_at(alan);
        // İlmek ekranda çok küçükse düz renk göster (yanlış renk/hare oluşmasın)
        if self.orgu && self.genislik > 0 && resim.width() / self.genislik as f32 >= 3.0 {
            orgu_ciz(&painter, resim, self.genislik, &self.px);
        } else {
            painter.image(tex, resim, uv, Color32::WHITE);
        }
        // Sürüklemeden tıklama: resmin içindeki oran (0..1)
        yanit
            .interact_pointer_pos()
            .filter(|p| yanit.clicked() && resim.contains(*p))
            .map(|p| (p - resim.min) / resim.size())
    }

    fn govde(&mut self, ui: &mut egui::Ui, doc: &FormDocument) {
        let mut a = self.ayar.clone().unwrap_or_else(Ayar::oku);
        let Some((w, h, m)) = maske(doc) else {
            ui.label("Ana kesimin şekli okunamadı. Önce bir kalıp açın.");
            return;
        };
        if self.onceki.is_none() {
            self.onceki = Some(a.clone());
        }
        let (mut geri, mut ileri) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y),
            )
        });
        ui.horizontal(|ui| {
            geri |= ui
                .add_enabled(!self.geri.is_empty(), egui::Button::new("↶ Geri Al"))
                .clicked();
            ileri |= ui
                .add_enabled(!self.ileri.is_empty(), egui::Button::new("↷ İleri Al"))
                .clicked();
        });
        if geri {
            if let Some(eski) = self.geri.pop() {
                self.ileri.extend(self.onceki.replace(eski.clone()));
                a = eski;
            }
        } else if ileri {
            if let Some(yeni) = self.ileri.pop() {
                self.geri.extend(self.onceki.replace(yeni.clone()));
                a = yeni;
            }
        }
        ui.horizontal_top(|ui| {
            egui::ScrollArea::vertical().id_salt("sprey_ayar").show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(230.0);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut a.tip, 0, "Sprey");
                    ui.selectable_value(&mut a.tip, 1, "Lageli Baklava");
                    ui.selectable_value(&mut a.tip, 2, "Ekose");
                });
                sayi(ui, "Renk sayısı", &mut a.adet, 1, 3);
                if a.tip == 2 {
                    ekose_ui(ui, &mut a, &mut self.serit);
                } else {
                    let mut firca = self.firca.unwrap_or([0xF0, 0x96, 0x00]);
                    renk_secimi(ui, &mut a, &mut self.secili, &mut firca);
                    self.firca = Some(firca);
                    if a.tip == 1 {
                        sayi(ui, "Genişlik (iğne)", &mut a.en, 4, 200);
                        sayi(ui, "Boy (sıra)", &mut a.boy, 4, 400);
                        let mut dahil = a.zemin_dahil == 1;
                        ui.checkbox(&mut dahil, "Zemin rengi de sıraya girsin");
                        a.zemin_dahil = dahil as u32;
                        let siralar = ["Yatay sıralar", "Dikey sütunlar"];
                        egui::ComboBox::from_label("Renk sırası")
                            .selected_text(siralar[a.sira as usize])
                            .show_ui(ui, |ui| {
                                for (i, ad) in siralar.iter().enumerate() {
                                    ui.selectable_value(&mut a.sira, i as u32, *ad);
                                }
                            });
                        ui.horizontal(|ui| {
                            ui.label("Lage:");
                            ui.selectable_value(&mut a.cizgi, 0, "Yok");
                            ui.selectable_value(&mut a.cizgi, 1, "1 çizgi");
                            ui.selectable_value(&mut a.cizgi, 2, "2 çizgi");
                        });
                        let mut bb = a.bir_bir == 1;
                        ui.checkbox(&mut bb, "Lage 1x1 (1 sıra var, 1 sıra yok)");
                        a.bir_bir = bb as u32;
                        if a.cizgi == 2 {
                            sayi(ui, "Çizgi arası (iğne)", &mut a.ara, 1, 40);
                        }
                    } else {
                        sayi(ui, "Yoğunluk %", &mut a.yogunluk, 0, 100);
                        let adlar = [
                            "Alttan üste",
                            "Üstten alta",
                            "Soldan sağa",
                            "Sağdan sola",
                            "Eşit sprey (tüm alana)",
                        ];
                        egui::ComboBox::from_label("Yön")
                            .selected_text(adlar[a.yon as usize])
                            .show_ui(ui, |ui| {
                                for (i, ad) in adlar.iter().enumerate() {
                                    ui.selectable_value(&mut a.yon, i as u32, *ad);
                                }
                            });
                        sayi(ui, "Başlangıç %", &mut a.bas, 0, 100);
                        sayi(ui, "Bitiş %", &mut a.bit, 0, 100);
                        if ui.button("🎲 Yeniden Dağıt").clicked() {
                            a.tohum = a.tohum.wrapping_add(1);
                        }
                    }
                    if ui.button("💾 BMP Kaydet").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("BMP", &["bmp"])
                            .set_file_name("sprey.bmp")
                            .save_file()
                        {
                            a.yaz();
                            self.durum = match std::fs::write(&p, bmp(w, h, &uret(&a, w, h, &m))) {
                                Ok(()) => format!("Kaydedildi: {}", p.display()),
                                Err(e) => format!("Kaydedilemedi: {e}"),
                            };
                        }
                    }
                }
                ui.checkbox(&mut self.orgu, "🧶 Örgü Görünümü");
                if self.boy_orani == 0 {
                    self.boy_orani = 60;
                }
                if self.orgu {
                    sayi(ui, "İlmek boy oranı %", &mut self.boy_orani, 30, 150);
                }
                ui.label(format!("{w} iğne x {h} sıra"));
                ui.label(&self.durum);
            });
            });
            // Ön izleme yalnızca ayar ya da kalıp değişince yeniden üretilir
            let mut anahtar: Vec<u64> = a.sayilar().into_iter().map(u64::from).collect();
            anahtar.extend([w as u64, h as u64]);
            anahtar.extend([self.orgu as u64, self.boy_orani as u64]);
            anahtar.push(
                m.iter()
                    .fold(0u64, |s, &b| s.wrapping_mul(1_099_511_628_211) ^ b as u64 ^ 1),
            );
            if anahtar != self.son || self.tex.is_none() {
                let px = uret(&a, w, h, &m);
                let pixels = px
                    .chunks(w)
                    .rev()
                    .flatten()
                    .map(|c| Color32::from_rgb(c[0], c[1], c[2]))
                    .collect();
                let img = ColorImage { size: [w, h], pixels };
                self.tex = Some(ui.ctx().load_texture("sprey", img, TextureOptions::NEAREST));
                self.px = px;
                self.genislik = w;
                self.son = anahtar;
            }
            if let Some(tex) = self.tex.as_ref().map(egui::TextureHandle::id) {
                // İlmek ölçüsüne göre gerçek en/boy oranı
                let sx = stitches_to_mm(1000, &doc.header);
                let sy = rows_to_mm(1000, &doc.header);
                let boyut = if self.orgu {
                    let oran = self.boy_orani as f32 / 100.0;
                    egui::vec2(w as f32 * 0.74, h as f32 * oran)
                } else {
                    egui::vec2((w as f64 * sx) as f32, (h as f64 * sy) as f32)
                };
                let tik = ui.vertical(|ui| {
                    // Sığdırma hep 90 oranına göre: oran azalınca örgü boyu kısalır
                    let olcu = if self.orgu {
                        egui::vec2(boyut.x, h as f32 * 0.9)
                    } else {
                        boyut
                    };
                    self.on_izleme(ui, tex, boyut, olcu)
                }).inner;
                if let Some(t) = tik.filter(|_| a.tip == 1) {
                    let x = ((t.x * w as f32) as usize).min(w - 1);
                    let y = h - 1 - ((t.y * h as f32) as usize).min(h - 1);
                    if m[y * w + x] {
                        let k = hucre(&a, x, y, w, h);
                        let c = self.firca.unwrap_or([0xF0, 0x96, 0x00]);
                        a.ozel.retain(|o| o.0 != k);
                        a.ozel.push((k, c));
                        self.secili = 5;
                        ui.ctx().request_repaint();
                    }
                }
            }
        });
        // Fare bırakılınca değişiklik tek adım olarak geçmişe yazılır
        let degisti = self.onceki.as_ref().is_some_and(|o| o.sayilar() != a.sayilar());
        if degisti && !ui.input(|i| i.pointer.any_down()) {
            self.geri.extend(self.onceki.replace(a.clone()));
            self.ileri.clear();
        }
        self.ayar = Some(a);
    }
}
