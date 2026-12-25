//! Bilgisayarın diskine bağlı parola kontrolü.
//! Doğru parola bir kez girilir; aynı diskte bir daha sorulmaz.

use std::path::PathBuf;

// Parola burada düz metin olarak durmaz (exe'de "strings" ile aranamasın diye).
// PAROLAYI DEĞİŞTİRMEK İÇİN: aşağıdaki GIZLI_PAROLA dizisini yeniden üretmek gerekir,
// bunun için ayrı bir küçük araç kullanılmalı (Claude'dan yeni parola için tekrar iste).
const GIZLI_ANAHTAR: u8 = 0xA5;
const GIZLI_PAROLA: [u8; 14] = [
    225, 192, 214, 192, 203, 198, 204, 204, 214, 196, 148, 151, 150, 145,
];

/// Gerçek parolayı obfuscate edilmiş diziden çözer (çalışma anında bellekte oluşur).
fn parola() -> String {
    GIZLI_PAROLA
        .iter()
        .map(|b| (b ^ GIZLI_ANAHTAR) as char)
        .collect()
}

// HMAC imzalama için gizli anahtar; rastgele üretilip koda gömülmüştür,
// bir anlam ifade eden metin olmadığı için "strings" ile de fark edilmez.
const HMAC_ANAHTAR: [u8; 32] = [
    144, 183, 127, 45, 128, 94, 15, 214, 26, 63, 77, 80, 53, 103, 20, 62, 166, 45, 120, 26, 119,
    128, 19, 82, 196, 155, 169, 40, 0, 231, 165, 0,
];

/// Lisans varsa ya da doğru parola girilirse true döner. Vazgeçilirse false.
pub fn kontrol() -> bool {
    // Disk okunamazsa lisans verilmez (boş kimlik her bilgisayarda aynı olurdu).
    let Some(disk) = disk_seri_no() else {
        hata_goster("Disk seri numarası okunamadı.");
        return false;
    };
    let imza = imza(&disk);
    let yol = dosya_yolu();
    if std::fs::read_to_string(&yol).is_ok_and(|s| s.trim() == imza) {
        return true;
    }
    let mut yanlis = false;
    loop {
        match parola_sor(&disk, yanlis) {
            None => return false,
            Some(p) if p == parola() => break,
            Some(_) => yanlis = true,
        }
    }
    if let Some(klasor) = yol.parent() {
        let _ = std::fs::create_dir_all(klasor);
    }
    let _ = std::fs::write(yol, imza);
    true
}

fn gizli_komut(program: &str) -> std::process::Command {
    #[allow(unused_mut)]
    let mut komut = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        komut.creation_flags(0x0800_0000); // siyah pencere açılmasın
    }
    komut
}

/// Görsel parola penceresi. İptal edilirse ya da açılamazsa None.
fn parola_sor(disk: &str, yanlis: bool) -> Option<String> {
    const PENCERE: &str = r"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()

function Renk($r,$g,$b) { [Drawing.Color]::FromArgb($r,$g,$b) }
function Yazi($boy,$stil) { New-Object Drawing.Font('Segoe UI', $boy, [Drawing.FontStyle]$stil) }
function Etiket($metin,$x,$y,$w,$h,$font,$renk) {
    $e = New-Object Windows.Forms.Label
    $e.Text = $metin
    $e.SetBounds($x,$y,$w,$h)
    $e.Font = $font
    $e.ForeColor = $renk
    $e.BackColor = [Drawing.Color]::Transparent
    $e
}
function Dugme($metin,$x,$arka,$on) {
    $d = New-Object Windows.Forms.Button
    $d.Text = $metin
    $d.SetBounds($x,236,120,36)
    $d.FlatStyle = 'Flat'
    $d.FlatAppearance.BorderSize = 0
    $d.BackColor = $arka
    $d.ForeColor = $on
    $d.Font = Yazi 10 'Bold'
    $d.Cursor = [Windows.Forms.Cursors]::Hand
    $d
}

$f = New-Object Windows.Forms.Form
$f.Text = 'GİZEM YAZILIM - Lisans'
$f.ClientSize = '420,292'
$f.StartPosition = 'CenterScreen'
$f.FormBorderStyle = 'FixedDialog'
$f.MaximizeBox = $false
$f.MinimizeBox = $false
$f.TopMost = $true
$f.BackColor = Renk 245 247 250

$ust = New-Object Windows.Forms.Panel
$ust.SetBounds(0,0,420,82)
$ust.BackColor = Renk 24 40 72
$ust.Controls.Add((Etiket 'GİZEM YAZILIM' 22 12 380 36 (Yazi 18 'Bold') ([Drawing.Color]::White)))
$ust.Controls.Add((Etiket 'Lisans etkinleştirme' 25 50 380 22 (Yazi 10 'Regular') (Renk 170 190 225)))

$baslik = Etiket 'Parola' 24 100 370 22 (Yazi 10 'Bold') (Renk 40 45 60)

$t = New-Object Windows.Forms.TextBox
$t.SetBounds(24,124,372,30)
$t.Font = Yazi 12 'Regular'
$t.UseSystemPasswordChar = $true

$goster = New-Object Windows.Forms.CheckBox
$goster.Text = 'Parolayı göster'
$goster.SetBounds(24,162,160,24)
$goster.Font = Yazi 9 'Regular'
$goster.Add_CheckedChanged({ $t.UseSystemPasswordChar = -not $goster.Checked })

$hata = Etiket '' 190 164 206 22 (Yazi 9 'Bold') (Renk 200 40 40)
$hata.TextAlign = 'TopRight'
if ($env:GIZEM_YANLIS -eq '1') { $hata.Text = 'Parola yanlış!' }

$bilgi = Etiket ('Bu lisans şu diske bağlanacak:' + [Environment]::NewLine + $env:GIZEM_DISK) 24 192 372 36 (Yazi 8.5 'Regular') (Renk 110 118 135)
$bilgi.AutoEllipsis = $true

$ok = Dugme 'Giriş' 148 (Renk 37 99 235) ([Drawing.Color]::White)
$ok.DialogResult = 'OK'
$c = Dugme 'Çıkış' 276 (Renk 220 224 232) (Renk 40 45 60)
$c.DialogResult = 'Cancel'

$f.Controls.AddRange(@($ust,$baslik,$t,$goster,$hata,$bilgi,$ok,$c))
$f.AcceptButton = $ok
$f.CancelButton = $c
$f.Add_Shown({ $f.Activate(); $t.Focus() })
if ($f.ShowDialog() -ne 'OK') { exit 1 }
[Console]::Out.Write($t.Text)
";
    let cikti = gizli_komut("powershell")
        .args(["-NoProfile", "-STA", "-Command", PENCERE])
        .env("GIZEM_DISK", disk)
        .env("GIZEM_YANLIS", if yanlis { "1" } else { "0" })
        .output()
        .ok()?;
    cikti
        .status
        .success()
        .then(|| String::from_utf8_lossy(&cikti.stdout).into_owned())
}

fn hata_goster(mesaj: &str) {
    const KUTU: &str = r"
Add-Type -AssemblyName System.Windows.Forms
[void][Windows.Forms.MessageBox]::Show($env:GIZEM_MESAJ, 'GİZEM YAZILIM', 'OK', 'Error')
";
    let _ = gizli_komut("powershell")
        .args(["-NoProfile", "-STA", "-Command", KUTU])
        .env("GIZEM_MESAJ", mesaj)
        .output();
}

fn dosya_yolu() -> PathBuf {
    let kok = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    kok.join("GizemYazilim").join("lisans.dat")
}

/// Disk seri no + parola, gizli anahtarla HMAC-SHA256 imzalanır.
/// Disk ya da parola değişirse (veya biri dosyayı elle uydurmaya çalışırsa) imza tutmaz.
fn imza(disk: &str) -> String {
    let veri = format!("{disk}|{}|GIZEM", parola());
    let ozet = hmac_sha256(&HMAC_ANAHTAR, veri.as_bytes());
    ozet.iter().map(|b| format!("{b:02x}")).collect()
}

// ---- Dışarıdan kütüphane eklemeden, sade bir SHA-256 / HMAC-SHA256 ----

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256(mesaj: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_uzunlugu = (mesaj.len() as u64) * 8;
    let mut veri = mesaj.to_vec();
    veri.push(0x80);
    while veri.len() % 64 != 56 {
        veri.push(0);
    }
    veri.extend_from_slice(&bit_uzunlugu.to_be_bytes());

    for parca in veri.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                parca[i * 4],
                parca[i * 4 + 1],
                parca[i * 4 + 2],
                parca[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut sonuc = [0u8; 32];
    for (i, parca) in h.iter().enumerate() {
        sonuc[i * 4..i * 4 + 4].copy_from_slice(&parca.to_be_bytes());
    }
    sonuc
}

fn hmac_sha256(anahtar: &[u8], mesaj: &[u8]) -> [u8; 32] {
    const BLOK: usize = 64;
    let mut k = [0u8; BLOK];
    if anahtar.len() > BLOK {
        let h = sha256(anahtar);
        k[..32].copy_from_slice(&h);
    } else {
        k[..anahtar.len()].copy_from_slice(anahtar);
    }

    let mut ipad = [0x36u8; BLOK];
    let mut opad = [0x5cu8; BLOK];
    for i in 0..BLOK {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }

    let mut ic = ipad.to_vec();
    ic.extend_from_slice(mesaj);
    let ih = sha256(&ic);

    let mut oc = opad.to_vec();
    oc.extend_from_slice(&ih);
    sha256(&oc)
}

/// Windows'un kurulu olduğu fiziksel diskin modeli ve seri numarası.
/// Yönetici yetkisi istemez. Seri numarası okunamazsa None.
fn disk_seri_no() -> Option<String> {
    const SORGU: &str = r"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$s = 'ASSOCIATORS OF {Win32_LogicalDisk.DeviceID=''' + $env:SystemDrive + '''} WHERE AssocClass=Win32_LogicalDiskToPartition'
$p = @(Get-WmiObject -Query $s)[0]
if ($p -eq $null) { exit 1 }
$d = Get-WmiObject Win32_DiskDrive -Filter ('Index=' + $p.DiskIndex)
$seri = ([string]$d.SerialNumber).Trim()
if ($seri -eq '') { exit 1 }
[Console]::Out.Write(([string]$d.Model).Trim() + ' / ' + $seri)
";
    let cikti = gizli_komut("powershell")
        .args(["-NoProfile", "-Command", SORGU])
        .output()
        .ok()?;
    let seri = String::from_utf8_lossy(&cikti.stdout).trim().to_owned();
    (cikti.status.success() && !seri.is_empty()).then_some(seri)
}
