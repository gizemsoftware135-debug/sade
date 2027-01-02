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
        v.extend([self.ara, self.sira, self.zemin_dahil]);
        v
    }

    fn oku() -> Self {
        let mut v: Vec<u32> = dosya()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| t.split_whitespace().filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        // Eski kayıt (yalnız sprey, 10 sayı) baklava varsayılanlarıyla tamamlanır.
        if v.len() == 10 {
            v.extend(Self::default().sayilar().into_iter().skip(10));
        }
        if v.len() != 18 {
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
            tip: v[10].min(1),
            en: v[11].clamp(4, 200),
            boy: v[12].clamp(4, 400),
            cizgi: v[13].min(2),
            lage: rgb(v[14]),
            ara: v[15].clamp(1, 40),
            sira: v[16].min(1),
            zemin_dahil: v[17].min(1),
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

/// Lageli baklava. Orta baklava kalıbın tam ortasındadır; desen ortadan iki yana
/// ve yukarı/aşağı aynalanır. Yalnız tam sayı hesabı: yuvarlama simetriyi bozamaz.
fn baklava(a: &Ayar, x: usize, y: usize, w: usize, h: usize) -> [u8; 3] {
    let (en, boy) = (a.en as i64, a.boy as i64);
    // Yarım ilmek biriminde ortaya uzaklık
    let dx = (2 * x as i64 + 1 - w as i64).abs();
    let dy = (2 * y as i64 + 1 - h as i64).abs() + boy;
    let d = 2 * en * boy;
    let (u, v) = (dx * boy + dy * en, dx * boy - dy * en);
    // Çizgi kalınlığı: kopmadan tek ilmek
    let yari = en.max(boy);
    let kay = if a.cizgi == 2 { a.ara as i64 * boy } else { 0 };
    let uzerinde = |t: i64| ((t.rem_euclid(d) - d / 2).abs() - kay).abs() <= yari;
    if a.cizgi > 0 && (uzerinde(u) || uzerinde(v)) {
        return a.lage;
    }
    let (i, j) = (u.div_euclid(d), v.div_euclid(d));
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

fn uret(a: &Ayar, w: usize, h: usize, m: &[bool]) -> Vec<[u8; 3]> {
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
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

impl SpreyDesen {
    pub fn show(&mut self, ctx: &Context, doc: &FormDocument) {
        if !self.open {
            return;
        }
        let id = egui::ViewportId::from_hash_of("sprey_desen");
        let builder = egui::ViewportBuilder::default()
            .with_title("Sprey Desen")
            .with_inner_size([720.0, 560.0]);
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

    fn govde(&mut self, ui: &mut egui::Ui, doc: &FormDocument) {
        let mut a = self.ayar.clone().unwrap_or_else(Ayar::oku);
        let Some((w, h, m)) = maske(doc) else {
            ui.label("Ana kesimin şekli okunamadı. Önce bir kalıp açın.");
            return;
        };
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(230.0);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut a.tip, 0, "Sprey");
                    ui.selectable_value(&mut a.tip, 1, "Lageli Baklava");
                });
                ui.horizontal(|ui| {
                    ui.label("Zemin:");
                    ui.color_edit_button_srgb(&mut a.zemin);
                });
                ui.add(egui::Slider::new(&mut a.adet, 1..=3).text("Renk sayısı"));
                ui.horizontal(|ui| {
                    ui.label(if a.tip == 1 { "Baklava:" } else { "Sprey:" });
                    for c in a.renk.iter_mut().take(a.adet as usize) {
                        ui.color_edit_button_srgb(c);
                    }
                });
                if a.tip == 1 {
                    ui.add(egui::Slider::new(&mut a.en, 4..=200).text("Genişlik (iğne)"));
                    ui.add(egui::Slider::new(&mut a.boy, 4..=400).text("Boy (sıra)"));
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
                        ui.color_edit_button_srgb(&mut a.lage);
                    });
                    if a.cizgi == 2 {
                        ui.add(egui::Slider::new(&mut a.ara, 1..=40).text("Çizgi arası (iğne)"));
                    }
                } else {
                    ui.add(egui::Slider::new(&mut a.yogunluk, 0..=100).text("Yoğunluk %"));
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
                    ui.add(egui::Slider::new(&mut a.bas, 0..=100).text("Başlangıç %"));
                    ui.add(egui::Slider::new(&mut a.bit, 0..=100).text("Bitiş %"));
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
                ui.label(format!("{w} iğne x {h} sıra"));
                ui.label(&self.durum);
            });
            // Ön izleme yalnızca ayar ya da kalıp değişince yeniden üretilir
            let mut anahtar: Vec<u64> = a.sayilar().into_iter().map(u64::from).collect();
            anahtar.extend([w as u64, h as u64]);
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
                self.son = anahtar;
            }
            if let Some(t) = &self.tex {
                // İlmek ölçüsüne göre gerçek en/boy oranı
                let sx = stitches_to_mm(1000, &doc.header);
                let sy = rows_to_mm(1000, &doc.header);
                let boyut = egui::vec2((w as f64 * sx) as f32, (h as f64 * sy) as f32);
                let alan = ui.available_size();
                let k = (alan.x / boyut.x).min(alan.y / boyut.y);
                ui.image((t.id(), boyut * k));
            }
        });
        self.ayar = Some(a);
    }
}
