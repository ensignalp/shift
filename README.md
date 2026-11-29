<p align="center">
  <img src="data/icons/hicolor/128x128/apps/com.ensignsoft.Shift.png" width="104" alt="Shift logosu">
</p>

<h1 align="center">Shift</h1>

<p align="center">
  <b>FTP, FTPS ve SFTP için modern, hafif Linux dosya aktarım istemcisi.</b><br>
  Yerel ve uzak iki panel · sürükle-bırak · kopmayan bağlantı · Rust + GTK 4
</p>

<p align="center">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Linux-2b2d31?style=flat-square">
  <img alt="Protokoller" src="https://img.shields.io/badge/FTP%20·%20FTPS%20·%20SFTP-3b82f6?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-b7410e?style=flat-square">
  <img alt="GTK" src="https://img.shields.io/badge/GTK-4.12%2B-4a86cf?style=flat-square">
  <a href="https://github.com/ensignalp/shift/releases/latest"><img alt="İndir" src="https://img.shields.io/github/v/release/ensignalp/shift?label=indir&style=flat-square&color=22a35a"></a>
</p>

<p align="center">
  <img src="docs/screenshots/aktarimlar.png" width="820" alt="Shift: solda yerel, sağda uzak dosya paneli, altta tamamlanmış bir yüklemeyi gösteren Aktarımlar paneli">
</p>

---

## İçindekiler

- [Neden Shift?](#neden-shift)
- [Ekran görüntüleri](#ekran-görüntüleri)
- [Özellikler](#özellikler)
- [Kurulum](#kurulum)
- [Kullanım ve kısayollar](#kullanım-ve-kısayollar)
- [Ayarlar](#ayarlar)
- [Veriler ve güvenlik](#veriler-ve-güvenlik)
- [Kaynaktan derleme](#kaynaktan-derleme)
- [Geliştirme](#geliştirme)
- [Bilinen eksikler](#bilinen-eksikler)
- [Lisans ve teşekkürler](#lisans-ve-teşekkürler)

## Neden Shift?

- **Tek pencerede iki taraf:** solda bilgisayarınız, sağda sunucu. Dosyayı sürükleyin, bırakın.
- **Paylaşımlı hostinglerde kopmaz:** 60 saniyede bağlantıyı kesen sunucularda (ör. Pure-FTPd) bağlantıyı canlı tutar, kopmuşsa sessizce yeniden bağlanır.
- **Hafif:** tek bir ~4 MB ikili; Electron yok, libadwaita yok. Sistemdeki GTK 4'ü kullanır.
- **Her masaüstünde aynı görünüm:** GNOME, KDE Plasma, XFCE, Cinnamon… Açık/koyu temayı ve vurgu rengini masaüstünden alır.
- **Yalnızca dosya aktarımına odaklı:** terminal, eklenti, hesap yok.

## Ekran görüntüleri

| Sunucular ve hızlı bağlantı | Dosyalar (koyu) |
| --- | --- |
| <img src="docs/screenshots/sunucular.png" width="420" alt="Sunucu kartları ve hızlı bağlantı çubuğu"> | <img src="docs/screenshots/dosyalar.png" width="420" alt="Yerel ve uzak panel, dosya türüne göre simgeler"> |
| **Dosyalar (açık tema)** | **Sunucu düzenleyici** |
| <img src="docs/screenshots/dosyalar-acik.png" width="420" alt="Açık temada iki panel"> | <img src="docs/screenshots/duzenle-acik.png" width="420" alt="Sağdan açılan yüzen sunucu düzenleyici"> |
| **Ayarlar — Görünüm** | **Ayarlar — FTP** |
| <img src="docs/screenshots/ayarlar.png" width="420" alt="Ayarlar penceresi, Görünüm sekmesi"> | <img src="docs/screenshots/ayarlar-ftp.png" width="420" alt="Ayarlar penceresi, FTP sekmesi"> |
| **Ayarlar — Hakkında** | **Sağ tık menüsü** |
| <img src="docs/screenshots/ayarlar-hakkinda.png" width="420" alt="Hakkında sekmesi"> | <img src="docs/screenshots/sag-tik-menu.png" width="260" alt="Seçili öğe başlıklı sağ tık menüsü"> |

## Özellikler

### Sunucular
- Kayıtlı sunucular kart ızgarasında; karta tıklayınca bağlanır. Protokole göre renkli simge.
- **Hızlı bağlantı:** `sftp://root@192.168.1.10:22/var/www` yazıp Enter. Protokol, kullanıcı, port ve başlangıç dizini adresten okunur; parola sorulur, istenirse sunucu kaydedilir.
- **Sunucu düzenleyici:** sağdan kayarak açılan yüzen panel. Etiket, adres, protokol, port, kullanıcı, parola, SSH anahtarı (veya `ssh-agent`); "Gelişmiş" bölümünde varsayılan yerel/uzak dizin, gizli dosyalar, FTP pasif/aktif mod, çakışma politikası (üzerine yaz / atla / yeniden adlandır) ve FTPS sertifika doğrulaması.

### Dosyalar (iki panel)
- Solda **Yerel**, sağda **Uzak** panel; ayırıcı sürüklenebilir, oran hatırlanır.
- **Sürükle-bırak:** satırları paneller arasında sürükleyerek yükleyin/indirin. Bir klasör satırının üstüne bırakılırsa o klasöre gider; hedef, sürüklerken `Yükle → /yol` ipucuyla gösterilir. Dosya yöneticisinden uzak panele de bırakılabilir.
- **Klasörler içerikleriyle** aktarılır (özyinelemeli), tek bir ilerleme satırında toplam boyutla.
- **Tek tıkla klasöre gir** (Ayarlar'dan çift tıka çevrilebilir); dosyalar tıkla seçilir, çift tıkla açılır.
- **Çoklu seçim:** araç çubuğundaki **Seç** düğmesi satırlarda seçim dairelerini açar ve üstte `N seçili · Tümü · Yükle · Sil · Bitti` çubuğunu gösterir (`Esc` ile çıkılır). Her zaman Ctrl/Shift+tık ve boş alandan sürükleyerek kutu seçimi de çalışır.
- Geri / ileri / üst klasör, tıklanabilir yol çubuğu, arama, gizli dosyalar, yeni klasör, yeniden adlandırma, silme (yerelde çöp kutusuna), "Yolu kopyala".
- **Dosya türüne göre simgeler:** kod ve yapılandırma dosyalarında VS Code'daki Material Icon Theme simgeleri (JS, TS, React, Python, Rust, Docker, `.env`, `package.json`…), `src`, `node_modules`, `.git` gibi bilinen klasörlere özel simgeler; PDF, ofis, resim, video ve arşivlerde masaüstünün kendi (ör. Adwaita) simgeleri.

### Aktarımlar ve bağlantı
- Canlı ilerleme çubuğu, aktarılan/toplam boyut, hız ve **iptal**.
- **Hız sınırı** (KB/s) ve sunucu başına çakışma politikası.
- **Kopmayan bağlantı:** boştaki bağlantıya ayarlanabilir aralıkla `NOOP`; sunucu yine de kapatmışsa bir sonraki işlemden önce kayıtlı profille otomatik yeniden bağlanma.
- Bağlantı, okuma ve SSH el sıkışmasında **zaman aşımı** — yanıt vermeyen sunucuda donmaz, anlaşılır bir hata gösterir.
- FTP/FTPS oturumları **ikili moda** (`TYPE I`) geçer; arşiv, resim gibi dosyalar bozulmadan aktarılır.
- FTPS'te varsayılan olarak katı TLS sertifika doğrulaması.

### Arayüz
- Yüzen kartlar: kenar çubuğu (`Ctrl+B` ile gizlenir), dosya panelleri, alt panel (`Ctrl+J`).
- **Alt panel:** Günlük (renkli komut/yanıt kaydı, kopyala/temizle) ve Aktarımlar sekmeleri; yüksekliği üst kenarından sürüklenir, kapalıyken son günlük satırı görünür.
- Açık/koyu tema masaüstünü izler; vurgu rengi masaüstünden (GNOME 47+, KDE Plasma 6) veya 7 hazır renkten.
- GNOME ailesinde başlık çubuğunu Shift çizer (yuvarlak köşeli pencere); KDE, XFCE gibi masaüstlerinde pencere yöneticisi çizer.
- Sayfa, panel, menü ve bildirimlerde animasyonlar; Shift'e özel hata ve onay pencereleri.

## Kurulum

**Hazır paketler:** [Releases → v1.0.0](https://github.com/ensignalp/shift/releases/tag/v1.0.0)

| Paket | Doğrudan indirme |
| --- | --- |
| AppImage (tüm dağıtımlar) | [Shift-1.0.0-x86_64.AppImage](https://github.com/ensignalp/shift/releases/download/v1.0.0/Shift-1.0.0-x86_64.AppImage) |
| RPM (Fedora / RHEL) | [shift-1.0.0-1.fc44.x86_64.rpm](https://github.com/ensignalp/shift/releases/download/v1.0.0/shift-1.0.0-1.fc44.x86_64.rpm) |
| DEB (Debian / Ubuntu) | [shift_1.0.0_amd64.deb](https://github.com/ensignalp/shift/releases/download/v1.0.0/shift_1.0.0_amd64.deb) |

Bütünlük kontrolü: [SHA256SUMS.txt](https://github.com/ensignalp/shift/releases/download/v1.0.0/SHA256SUMS.txt) → `sha256sum -c SHA256SUMS.txt`

### Paketleri kendiniz derleme

Hazır paketler tek komutla üretilir (çıktılar `dist/` klasörüne yazılır):

```bash
APPIMAGETOOL=/yol/appimagetool-x86_64.AppImage packaging/build-packages.sh   # rpm + deb + AppImage
packaging/build-packages.sh rpm deb                                          # yalnızca bazıları
```

`appimagetool`: <https://github.com/AppImage/appimagetool/releases>

### AppImage (tüm dağıtımlar)

```bash
chmod +x Shift-1.0.0-x86_64.AppImage
./Shift-1.0.0-x86_64.AppImage
```

FUSE yüklü değilse: `./Shift-1.0.0-x86_64.AppImage --appimage-extract-and-run`

### Fedora / RHEL (RPM)

```bash
sudo dnf install ./shift-1.0.0-1.fc44.x86_64.rpm
# aynı sürümün üzerine yeniden kurmak için: sudo dnf reinstall ./shift-1.0.0-1.fc44.x86_64.rpm
```

### Debian / Ubuntu (DEB)

```bash
sudo apt install ./shift_1.0.0_amd64.deb
```

Kurulan komut **`shift-client`**'tır (`shift` bir kabuk komutu olduğu için). Uygulama menüsünde **Shift** olarak görünür.

### Sistem gereksinimleri

| | |
| --- | --- |
| GTK | 4.12 veya üzeri (pakete gömülü değildir, sistemdekini kullanır) |
| OpenSSL | 3.x |
| glibc | 2.38+ (Fedora 44'te derlenmiş paketler için): Fedora 39+, Ubuntu 24.04+, Debian 13+, güncel Arch |

Debian 12 (GTK 4.8) desteklenmez. Daha eski bir dağıtım için paketleri o dağıtımda derleyin.

## Kullanım ve kısayollar

| Kısayol | İşlev |
| --- | --- |
| `Ctrl+N` | Yeni sunucu |
| `Ctrl+,` | Ayarlar |
| `Ctrl+B` | Kenar çubuğunu gizle/göster |
| `Ctrl+J` | Alt paneli (Günlük/Aktarımlar) aç/kapat |
| `Alt+1` / `Alt+2` | Sunucular / Dosyalar |
| `F5`, `Ctrl+R` | Klasörü yenile |
| `Ctrl+F` | Klasörde ara |
| `Alt+Yukarı`, `Backspace` | Üst klasör |
| `Alt+Sol` / `Alt+Sağ` | Geri / ileri |
| `F2` | Yeniden adlandır |
| `Delete` | Sil (yerelde çöp kutusuna) |
| `Ctrl+A` | Tümünü seç |
| `Esc` | Seçim modundan çık |

## Ayarlar

Ayarlar modal bir pencerede, altı sekmede. Değişiklikler anında uygulanır ve `~/.config/shift/settings.json` dosyasına yazılır.

| Sekme | Seçenekler |
| --- | --- |
| **Görünüm** | Tema, vurgu rengi, renkli/sade dosya simgeleri, pencere köşesi, kart köşesi, yoğunluk, başlık çubuğu, kenar çubuğu, alt panel |
| **Davranış** | Klasörü tek/çift tıkla açma, klasörler önce, tarih biçimi, yerel gizli dosyalar, yerel başlangıç klasörü, silmeden önce sorma, açılışta son sunucuya bağlanma |
| **Aktarımlar** | Hız sınırı, yeni sunucularda çakışma politikası, bitince bildirim, tamamlananları kaldırma |
| **FTP** | Bağlantı zaman aşımı, canlı tutma aralığı, pasif mod ve FTPS doğrulama varsayılanları |
| **SFTP** | Varsayılan SSH anahtarı, ssh-agent, canlı tutma aralığı, yüklenen dosya izinleri (ör. `644`) |
| **Hakkında** | Sürüm, özellikler, sistem bilgisi, hata raporu için kopyalanabilir bilgi, lisanslar |

## Veriler ve güvenlik

| Dosya | İçerik |
| --- | --- |
| `~/.config/shift/servers.json` | Kayıtlı sunucular (parolalar dahil) — dosya `0600`, klasör `0700` izinleriyle |
| `~/.config/shift/settings.json` | Ayarlar, pencere ve panel boyutları |
| `~/.config/shift/appearance` | Tema seçimi: `system`, `light` veya `dark` |

> **Not:** Parolalar henüz sistem anahtarlığında değil, `servers.json` içinde düz metin olarak durur (yalnızca sizin okuyabileceğiniz izinlerle). SFTP için parola yerine SSH anahtarı veya `ssh-agent` önerilir.

İndirilen dosyalar yerel panelde açık olan klasöre kaydedilir.

## Kaynaktan derleme

| Araç | Sürüm |
| --- | --- |
| Rust | güncel stable |
| GTK | 4.12+ geliştirme paketi |
| Diğer | `pkg-config`, `glib-compile-resources`, OpenSSL geliştirme paketi |

```bash
# Fedora
sudo dnf install rust cargo gtk4-devel openssl-devel pkgconf-pkg-config
# Debian / Ubuntu
sudo apt install rustc cargo libgtk-4-dev libssl-dev pkg-config libglib2.0-dev-bin
# Arch
sudo pacman -S rust gtk4 openssl pkgconf

cargo build --release
./target/release/shift
```

Paket kurmadan kullanıcıya kurmak için:

```bash
install -Dm755 target/release/shift ~/.local/bin/shift-client
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "data/icons/hicolor/${s}x${s}/apps/com.ensignsoft.Shift.png" \
    "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/com.ensignsoft.Shift.png"
done
install -Dm644 data/com.ensignsoft.Shift.desktop ~/.local/share/applications/com.ensignsoft.Shift.desktop
```

## Geliştirme

### Proje yapısı

```
src/
  main.rs            pencere, kenar çubuğu, alt panel, olay döngüsü, aktarım işleri
  engine.rs          FTP/FTPS (suppaftp) ve SFTP (ssh2); zaman aşımı, hız sınırı
  local_fs.rs        yerel klasör listeleme, çöp kutusu, klasör tarama
  settings.rs        settings.json okuma/yazma
  models.rs          ServerProfile, Protocol, FileItem
  server_store.rs    servers.json okuma/yazma
  ui/
    explorer.rs      yerel/uzak dosya paneli (GtkColumnView), sürükle-bırak, seçim modu, menüler
    file_icons.rs    dosya/klasör simgesi seçimi
    hosts.rs         Sunucular sayfası, hızlı bağlantı, düzenleyici
    settings_page.rs Ayarlar penceresi
    theme.rs         tasarım sistemi: palet, bileşen stilleri, animasyonlar
    accent.rs        masaüstü vurgu rengi (XDG portal)
    transfers.rs     Aktarımlar sekmesi
    log_page.rs      Günlük sekmesi
    widgets.rs       ortak bileşenler (diyaloglar, bildirim, segmentli seçici)
    icons.rs         arayüz simge adları
packaging/           RPM, DEB, AppImage betiği ve AppStream metainfo
data/                uygulama simgesi, arayüz simgeleri, GResource
```

### Test

```bash
cargo test
```

### Hata ayıklama ortam değişkenleri

Gerçek sunucu verilerine dokunmadan denemek için `XDG_CONFIG_HOME=/tmp/shift-test` kullanın.

| Değişken | Etki |
| --- | --- |
| `SHIFT_CSD=1` / `0` | Başlık çubuğunu uygulama mı, masaüstü mü çizsin |
| `SHIFT_SNAPSHOT=/yol.png` | Pencereyi (ve açık diyalog/menüleri) PNG olarak kaydedip çıkar; ayrı süreç olarak açılır |
| `SHIFT_SNAPSHOT_DELAY=ms` | Görüntü almadan önce bekleme (varsayılan 1500) |
| `SHIFT_ACTION=…` | Açılışta eylem: `site-manager`, `show-files`, `show-settings`, `toggle-log`, `show-transfers`, `toggle-panel`, `toggle-sidebar`, `about` |
| `SHIFT_SETTINGS_TAB=…` | Ayarları bu sekmede aç: `appearance`, `behaviour`, `transfers`, `ftp`, `sftp`, `about` |
| `SHIFT_AUTOCONNECT=N` | Açılışta N'inci kayıtlı sunucuya bağlan |
| `SHIFT_DEBUG_UPLOAD=/yol` | Bağlanınca bu dosya/klasörü yükle (sürükle-bırakla aynı yol) |
| `SHIFT_DEBUG_DOWNLOAD=ad` | Bağlanınca uzak dizindeki bu öğeyi indir |
| `SHIFT_DEBUG_DELAY_MS=ms` | `SHIFT_DEBUG_UPLOAD`'u bağlandıktan bu kadar sonra başlat |
| `SHIFT_DEBUG_MENU=local\|remote\|local-more\|remote-more` | Bağlanınca sağ tık veya "Diğer" menüsünü aç |
| `SHIFT_DUMP_TREE=1` | Bileşen ağacını konum ve boyutlarıyla stderr'e yaz |
| `SHIFT_DEBUG=1` | CSS hatalarını ve sürükle-bırak olaylarını yaz |

## Bilinen eksikler

- Parolalar sistem anahtarlığında değil, `servers.json` içinde (`0600`) düz metin.
- Aktarımlar tek oturum bağlantısı üzerinden sırayla yapılır; uzun bir aktarım sürerken uzak panelde gezinme aktarım bitince yanıt verir.
- Uzak panelden masaüstündeki dosya yöneticisine sürükleyip bırakma yok (yerel panele bırakın).
- Shift yalnızca dosya aktarımı yapar; SSH terminali yoktur (SFTP, SSH bağlantısını yalnızca dosya aktarımı için kullanır).
- Pencere köşe yarıçapı yalnızca başlık çubuğunu Shift çizdiğinde uygulanır.
- Arayüz yalnızca Türkçe.

## Lisans ve teşekkürler

Shift'in kendi lisansı henüz belirlenmedi.

Üçüncü parti bileşenler:

- [Phosphor Icons](https://phosphoricons.com) — arayüz simgeleri, MIT Lisansı (`data/icons/shift/LICENSE-phosphor`).
- [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) — dosya ve klasör simgeleri, MIT Lisansı (`data/icons/material/LICENSE-material-icon-theme`).
- [Uiverse.io — vinodjangid07/moody-rabbit-65](https://uiverse.io/vinodjangid07/moody-rabbit-65) — anahtar (switch) tasarımı, MIT Lisansı, Copyright (c) vinodjangid07 (Vinod Jangid); GTK uyarlaması `src/ui/theme.rs` içinde.
- [suppaftp](https://crates.io/crates/suppaftp), [ssh2](https://crates.io/crates/ssh2), [gtk4-rs](https://gtk-rs.org) — FTP/FTPS, SFTP ve arayüz kütüphaneleri.

Tasarım: yerleşim Termius'tan esinlenir; renk paleti ve kart dili Ensignsoft'un quick-send ve Kota uygulamalarıyla ortaktır.
