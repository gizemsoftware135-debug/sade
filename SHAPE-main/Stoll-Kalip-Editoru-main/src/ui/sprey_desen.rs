//! Kalıp şekline göre renkli sprey (dağınık nokta) deseni ve 24-bit BMP çıktısı.
//! 1 piksel = 1 ilmek. Kalıp dosyasını ve M1plus'ı değiştirmez.
use egui::{Color32, ColorImage, Context, Sense, TextureHandle, TextureOptions, ViewportCommand};
use stoll_kalip_editoru::math::{evaluate_document_geometry, rows_to_mm, stitches_to_mm};
use stoll_kalip_editoru::model::FormDocument;

/// Paint tarzı 20 renkli hazır palet
const PALET: [[u8; 3]; 20] = [,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
 ,
];

pub struct SpreyDesen {
    pub open: bool,
    ayar: Option<Ayar>,
    tex: Option<TextureHandle>,
    son: Vec<u64>,
    son_px: Vec<[u8; 3]>,
    aktif_hedef: usize, // 0: Kalıp Dışı, 1: Zemin, 2: Sprey 1, 3: Sprey 2, 4: Sprey 3
    damlalik_aktif: bool,
    durum: String,
}

impl Default for SpreyDesen {
    fn default() -> Self {
        Self {
            open: false,
            ayar: None,
            tex: None,
            son: Vec::new(),
            son_px: Vec::new(),
            aktif_hedef: 2,
            damlalik_aktif: false,
            durum: String::new(),
        }
    }
}

#[derive(Clone)]
struct Ayar {
    dis_zemin: [u8; 3],
    zemin: [u8; 3],
    renk: [[u8; 3]; 3],
    adet: u32,
    yogunluk: u32,
    mod_secim: u32, // 0: Normal (Sabit - 4 yöne eşit), 1: Geçişli (Gradyan)
    yon: u32,
    bas: u32,
    bit: u32,
    tohum: u32,
}

impl Default for Ayar {
    fn default() -> Self {
        Self {
            dis_zemin:,
            zemin:,
            renk: [[200, 30, 30], [30, 80, 200], [20, 140, 70]],
            adet: 1,
            yogunluk: 35,
            mod_secim: 0,
            yon: 0,
            bas: 0,
            bit: 100,
            tohum: 1,
        }
    }
}

impl Ayar {
    fn sayilar(&self) -> Vec<u32> {
        let rgb = |c: [u8; 3]| u32::from_be_bytes([0, c[0], c[1], c[2]]);
        let mut v = vec![rgb(self.dis_zemin), rgb(self.zemin)];
        v.extend(self.renk.iter().map(|&c| rgb(c)));
        v.extend([
            self.adet,
            self.yogunluk,
            self.mod_secim,
            self.yon,
            self.bas,
            self.bit,
            self.tohum,
        ]);
        v
    }

    fn oku() -> Self {
        let v: Vec<u32> = dosya()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|t| t.split_whitespace().filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        if v.len() != 12 {
            return Self::default();
        }
        let rgb = |n: u32| {
            let b = n.to_be_bytes();
            [b[1], b[2], b[3]]
        };
        Self {
            dis_zemin: rgb(v[0]),
            zemin: rgb(v[1]),
            renk: [rgb(v[2]), rgb(v[3]), rgb(v[4])],
            adet: v[5].clamp(1, 3),
            yogunluk: v[6].min(100),
            mod_secim: v[7].min(1),
            yon: v[8].min(3),
            bas: v[9].min(100),
            bit: v[10].min(100),
            tohum: v[11],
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
    Some(
        std::path::PathBuf::from(base)
            .join("StollKalipEditoru")
            .join("sprey.txt"),
    )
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
    let mut z =
        ((x as u64) << 40 ^ (y as u64) << 16 ^ t as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn uret(a: &Ayar, w: usize, h: usize, m: &[bool]) -> Vec<[u8; 3]> {
    (0..w * h)
        .map(|i| {
            if !m[i] {
                return a.dis_zemin;
            }

            let (x, y) = (i % w, i / w);
            let p = if a.mod_secim == 0 {
                // Normal (Sabit) Sprey: Yukarı, aşağı, sağ, sol tüm alana eşit yoğunluk
                a.yogunluk as f64 / 100.0
            } else {
                // Geçişli (Gradyan) Sprey
                let fx = x as f64 / (w.max(2) - 1) as f64;
                let fy = y as f64 / (h.max(2) - 1) as f64;
                let t = [fy, 1.0 - fy, fx, 1.0 - fx][a.yon as usize];
                let (b, s) = (a.bas as f64 / 100.0, a.bit as f64 / 100.0);
                let gecis = ((t - b) / (s - b).max(0.01)).clamp(0.0, 1.0);
                (1.0 - gecis) * a.yogunluk as f64 / 100.0
            };

            let r = rastgele(x, y, a.tohum);
            if ((r % 10_000) as f64) < p * 10_000.0 {
                a.renk[((r >> 32) % a.adet as u64) as usize]
            } else {
                a.zemin
            }
        })
        .collect()
}

/// Standart sıkıştırmasız 24-bit RGB BMP (BI_RGB) kodlayıcı.
fn bmp_24bit(w: usize, h: usize, px: &[[u8; 3]]) -> Vec<u8> {
    let stride = (w * 3 + 3) & !3;
    let pixel_bytes = stride * h;
    let file_size = 54 + pixel_bytes;

    let mut o = Vec::with_capacity(file_size);
    o.extend_from_slice(b"BM");
    o.extend_from_slice(&(file_size as u32).to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    o.extend_from_slice(&0u16.to_le_bytes());
    o.extend_from_slice(&54u32.to_le_bytes());

    o.extend_from_slice(&40u32.to_le_bytes());
    o.extend_from_slice(&(w as i32).to_le_bytes());
    o.extend_from_slice(&(h as i32).to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&24u16.to_le_bytes());
    o.extend_from_slice(&0u32.to_le_bytes());
    o.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    o.extend_from_slice(&2835i32.to_le_bytes());
    o.extend_from_slice(&2835i32.to_le_bytes());
    o.extend_from_slice(&0u32.to_le_bytes());
    o.extend_from_slice(&0u32.to_le_bytes());

    for row in px.chunks(w) {
        for c in row {
            o.extend_from_slice(&[c[2], c[1], c[0]]);
        }
        o.resize(o.len() + stride - w * 3, 0);
    }
    o
}

impl SpreyDesen {
    fn rengi_ata(a: &mut Ayar, hedef: usize, rgb: [u8; 3]) {
        match hedef {
            0 => a.dis_zemin = rgb,
            1 => a.zemin = rgb,
            2 => a.renk[0] = rgb,
            3 => a.renk[1] = rgb,
            4 => a.renk[2] = rgb,
            _ => {}
        }
    }

    pub fn show(&mut self, ctx: &Context, doc: &FormDocument) {
        if !self.open {
            return;
        }
        let id = egui::ViewportId::from_hash_of("sprey_desen");
        let builder = egui::ViewportBuilder::default()
            .with_title("Sprey Desen")
            .with_inner_size([800.0, 640.0]);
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
        if self.aktif_hedef > (a.adet as usize + 1) {
            self.aktif_hedef = 2;
        }

        let Some((w, h, m)) = maske(doc) else {
            ui.label("Ana kesimin şekli okunamadı. Önce bir kalıp açın.");
            return;
        };

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(255.0);

                ui.heading("Renkler");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.aktif_hedef, 0, "Kalıp Dışı:");
ui.color_edit_button_srgb(&mut a.dis_zemin);
});
ui.horizontal(|ui| {
ui.selectable_value(&mut self.aktif_hedef, 1, "Zemin:");
ui.color_edit_button_srgb(&mut a.zemin);
});
ui.add(egui::Slider::new(&mut a.adet, 1..=3).text("Sprey renk sayısı"));
for idx in 0..a.adet as usize {
ui.horizontal(|ui| {
ui.selectable_value(
&mut self.aktif_hedef,
idx + 2,
format!("Sprey {}:", idx + 1),
);
ui.color_edit_button_srgb(&mut a.renk[idx]);
});
}
ui.add_space(4.0);
ui.label("Hızlı Palet (Seçili alana tıkla):");
for satir in 0..2 {
ui.horizontal(|ui| {
ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
for sutun in 0..10 {
let rgb = PALET[satir * 10 + sutun];
let col = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
let (rect, resp) =
ui.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::click());
ui.painter().rect_filled(rect, 2.0, col);
ui.painter().rect_stroke(
rect,
2.0,
egui::Stroke::new(1.0, Color32::DARK_GRAY),
egui::epaint::StrokeKind::Inside,
);
if resp.clicked() {
Self::rengi_ata(&mut a, self.aktif_hedef, rgb);
}
}
});
}
ui.add_space(4.0);
ui.toggle_value(&mut self.damlalik_aktif, "💉 Önizlemeden Renk Seç (Damlalık)");
if self.damlalik_aktif {
ui.small("Sağdaki desen üzerine tıklayarak renk alın.");
}
ui.separator();
ui.heading("Sprey Ayarları");
ui.horizontal(|ui| {
ui.label("Mod:");
ui.selectable_value(&mut a.mod_secim, 0, "Normal (Eşit)");
ui.selectable_value(&mut a.mod_secim, 1, "Geçişli");
});
ui.add(egui::Slider::new(&mut a.yogunluk, 0..=100).text("Yoğunluk %"));
if a.mod_secim == 1 {
let adlar = ["Alttan üste", "Üstten alta", "Soldan sağa", "Sağdan sola"];
egui::ComboBox::from_label("Yön")
.selected_text(adlar[a.yon as usize])
.show_ui(ui, |ui| {
for (i, ad) in adlar.iter().enumerate() {
ui.selectable_value(&mut a.yon, i as u32, *ad);
}
});
ui.add(egui::Slider::new(&mut a.bas, 0..=100).text("Başlangıç %"));
ui.add(egui::Slider::new(&mut a.bit, 0..=100).text("Bitiş %"));
}
ui.add_space(6.0);
if ui.button("🎲 Yeniden Dağıt").clicked() {
a.tohum = a.tohum.wrapping_add(1);
}
if ui.button("💾 24-bit BMP Kaydet").clicked() {
if let Some(p) = rfd::FileDialog::new()
.add_filter("24-bit BMP", &["bmp"])
.set_file_name("sprey.bmp")
.save_file()
{
a.yaz();
let veri = bmp_24bit(w, h, &uret(&a, w, h, &m));
self.durum = match std::fs::write(&p, veri) {
Ok(()) => format!("24-bit BMP kaydedildi: {}", p.display()),
Err(e) => format!("Kaydedilemedi: {e}"),
};
}
}
ui.label(format!("{w} iğne x {h} sıra"));
ui.label(&self.durum);
});
let mut anahtar: Vec = a.sayilar().into_iter().map(u64::from).collect();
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
let img = ColorImage {
size: [w, h],
pixels,
};
self.tex = Some(ui.ctx().load_texture("sprey", img, TextureOptions::NEAREST));
self.son_px = px;
self.son = anahtar;
}
if let Some(t) = &self.tex {
let sx = stitches_to_mm(1000, &doc.header);
let sy = rows_to_mm(1000, &doc.header);
let boyut = egui::vec2((w as f64 * sx) as f32, (h as f64 * sy) as f32);
let alan = ui.available_size();
let k = (alan.x / boyut.x).min(alan.y / boyut.y);
let gosterim_boyut = boyut * k;
let (rect, resp) = ui.allocate_exact_size(gosterim_boyut, Sense::click());
ui.painter().image(
t.id(),
rect,
egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
Color32::WHITE,
);
if self.damlalik_aktif {
resp.clone().on_hover_cursor(egui::CursorIcon::Crosshair);
if resp.clicked() {
if let Some(pos) = resp.interact_pointer_pos() {
let rel_x = ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 0.9999);
let rel_y = ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 0.9999);
let px_x = (rel_x * w as f32) as usize;
let px_y = h - 1 - (rel_y * h as f32) as usize;
if let Some(&secilen_rgb) = self.son_px.get(px_y * w + px_x) {
Self::rengi_ata(&mut a, self.aktif_hedef, secilen_rgb);
self.damlalik_aktif = false;
}
}
}
}
}
});
self.ayar = Some(a);
}
}
