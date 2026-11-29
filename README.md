<p align="center">
  <img src="data/icons/hicolor/128x128/apps/com.ensignsoft.Shift.png" width="96" alt="Shift logosu">
</p>

<h1 align="center">Shift</h1>

<p align="center">
  FTP, FTPS ve SFTP için modern, hafif masaüstü dosya aktarım istemcisi.<br>
  Rust + GTK4 · GNOME, KDE Plasma, XFCE ve diğer Linux masaüstlerinde aynı görünüm.
</p>

<p align="center">
  <img src="docs/screenshots/sunucular.png" width="720" alt="Sunucular sayfası: hızlı bağlantı çubuğu ve sunucu kartları">
</p>

| Dosyalar: yerel ve uzak panel, altta günlük | Ayarlar |
| --- | --- |
| <img src="docs/screenshots/dosyalar.png" width="420" alt="Dosyalar sayfası: solda yerel, sağda uzak panel, altta günlük paneli"> | <img src="docs/screenshots/ayarlar.png" width="420" alt="Ayarlar penceresi: sekmeler, tema, vurgu rengi, pencere köşeleri"> |

<p align="center"><img src="docs/screenshots/duzenle-acik.png" width="420" alt="Açık temada sağdan açılan sunucu düzenleme paneli"></p>

## Özellikler

- **Sunucular** — kayıtlı sunucular kart ızgarasında; karta tıklayınca bağlanır. Protokole göre renkli simge (SFTP mavi, FTP turuncu, FTPS yeşil).
- **Hızlı bağlantı** — üstteki çubuğa `sftp://root@192.168.1.10:22/var/www` gibi bir adres yazıp Enter. Protokol, kullanıcı, port ve başlangıç dizini adresten okunur; parola sorulur, istenirse sunucu kaydedilir.
- **Sunucu düzenleyici** — sağdan kayarak açılan yüzen panel: etiket, adres, protokol, port, kullanıcı, parola, SSH anahtarı (veya `ssh-agent`) ve "Gelişmiş" bölümünde varsayılan dizinler, gizli dosya tercihi, FTP pasif/aktif modu, çakışma politikası (üzerine yaz/atla/yeniden adlandır) ve FTPS TLS sertifika seçeneği.
- **Dosyalar (iki panel)** — solda **Yerel**, sağda **Uzak**. Satırları paneller arasında **sürükleyip bırakarak** yükleyin/indirin; bir klasör satırına bırakılırsa o klasöre gider (hedef, sürüklerken "Yükle → /yol" ipucuyla gösterilir). Dosya yöneticisinden uzak panele de bırakılabilir. Klasörlere tek tıkla girilir (Ayarlar'dan çift tıka çevrilebilir), dosyalar tıkla seçilir, çift tıkla açılır. Çoklu seçim için araç çubuğundaki **Seç** düğmesi (satırlarda seçim daireleri ve üstte "N seçili · Tümü · Yükle · Sil · Bitti" çubuğu, Esc ile çıkış) veya Ctrl/Shift+tık; boş alandan sürükleyerek kutu seçimi. Geri/ileri/üst, yol çubuğu, arama (`Ctrl+F`), yenileme (`F5`), yeniden adlandırma (`F2`), silme (`Delete`), sağ tık menüsü. Klasörler içerikleriyle aktarılır; yerelde silinenler çöp kutusuna gider.
- **Kopmayan bağlantı** — boşta kalan bağlantı ayarlanabilir aralıkla (varsayılan 25 sn) `NOOP` ile canlı tutulur, bağlantı ve okuma işlemlerinde zaman aşımı vardır; sunucu yine de kapatırsa (ör. Pure-FTPd'nin 60 sn sınırı) bir sonraki işlemde kayıtlı profille otomatik yeniden bağlanılır.
- **Alt panel** — **Günlük** (renkli komut/yanıt kaydı) ve **Aktarımlar** (canlı ilerleme, hız, iptal) sekmeleri. Kenarından sürüklenerek yüksekliği ayarlanır, `Ctrl+J` veya etkin sekmeye tıklayınca kapanır; kapalıyken son günlük satırı durum çubuğu gibi görünür.
- **Ayarlar** (`Ctrl+,`, modal pencere) — **Görünüm** (tema, vurgu rengi, pencere köşesi ve kart köşesi ayrı, yoğunluk, başlık çubuğu, renkli/sade dosya simgeleri, kenar çubuğu ve alt panel), **Davranış** (tek/çift tıkla klasör açma, klasörler önce, tarih biçimi, yerel gizli dosyalar, başlangıç klasörü, silmeden önce sorma, açılışta son sunucuya bağlanma), **Aktarımlar** (hız sınırı, yeni sunucularda çakışma politikası, bildirimler), **FTP** (bağlantı zaman aşımı, canlı tutma aralığı, pasif mod ve FTPS doğrulama varsayılanları), **SFTP** (varsayılan SSH anahtarı, ssh-agent, canlı tutma, yüklenen dosya izinleri) ve **Hakkında** (sürüm, sistem bilgisi, kopyalanabilir hata raporu bilgisi, lisanslar).
- **Tasarım** — yüzen kartlar (kenar çubuğu `Ctrl+B` ile gizlenebilir, alt panel `Ctrl+J`), kartlar arası 3 px boşluk, segmentli seçiciler, Uiverse tabanlı anahtarlar, ince odak halkaları; sayfa, panel, menü ve bildirimlerde animasyon.
- **Görünüm** — açık/koyu mod masaüstünü izler, vurgu rengi masaüstünden gelir (GNOME 47+, KDE Plasma 6) veya Ayarlar'dan seçilir, yazı tipi sistemin yazı tipidir.
- **Masaüstüne uyum** — GNOME ailesinde başlık çubuğu uygulamanın içindedir; KDE, XFCE, MATE, Cinnamon gibi ortamlarda pencere başlığını ve düğmelerini masaüstü çizer (kendi düzeni ve temasıyla).

## Gereksinimler

| | Sürüm |
| --- | --- |
| Rust | güncel stable (1.98 ile derlendi) |
| GTK | 4.12+ (koyu modu masaüstünden otomatik izlemek için 4.20+ önerilir) |
| Derleme araçları | `pkg-config`, `glib-compile-resources` (glib2 geliştirme paketi), OpenSSL geliştirme paketi |

Fedora:

```bash
sudo dnf install rust cargo gtk4-devel openssl-devel pkgconf-pkg-config
```

Debian / Ubuntu (paket adları, denenmedi):

```bash
sudo apt install rustc cargo libgtk-4-dev libssl-dev pkg-config libglib2.0-dev-bin
```

Arch (denenmedi):

```bash
sudo pacman -S rust gtk4 openssl pkgconf
```

libadwaita **gerekmez**.

## Derleme ve çalıştırma

```bash
cargo build --release
./target/release/shift
```

## Paketler (RPM, DEB, AppImage)

```bash
APPIMAGETOOL=/yol/appimagetool-x86_64.AppImage packaging/build-packages.sh
# yalnızca bazıları: packaging/build-packages.sh rpm deb
```

Çıktılar `dist/` klasörüne yazılır:

| Dosya | Kurulum |
| --- | --- |
| `shift-<sürüm>-1.<dist>.x86_64.rpm` | `sudo dnf install ./shift-*.rpm` |
| `shift_<sürüm>_amd64.deb` | `sudo apt install ./shift_*_amd64.deb` |
| `Shift-<sürüm>-x86_64.AppImage` | `chmod +x Shift-*.AppImage && ./Shift-*.AppImage` |

Kurulan komut **`shift-client`**'tır (`shift` bir kabuk komutu olduğu için terminalden çalıştırılamaz). Uygulama menüsünde "Shift" olarak görünür.

Paketler GTK 4 ve OpenSSL 3'ü **içermez**, sistemdekini kullanır. İkili, derlendiği sistemin glibc sürümünü ister; Fedora 44'te derlenen paket glibc 2.38+ ister: Fedora 39+, Ubuntu 24.04+, Debian 13+. Debian 12 (GTK 4.8) desteklenmez.

## Elle kurulum (kullanıcı için)

```bash
cargo build --release
install -Dm755 target/release/shift ~/.local/bin/shift-client
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "data/icons/hicolor/${s}x${s}/apps/com.ensignsoft.Shift.png" \
    "$HOME/.local/share/icons/hicolor/${s}x${s}/apps/com.ensignsoft.Shift.png"
done
install -Dm644 data/com.ensignsoft.Shift.desktop ~/.local/share/applications/com.ensignsoft.Shift.desktop
```

`~/.local/bin` PATH'te olmalıdır. Kaldırmak için aynı dosyaları silmek yeterli.

## Veriler

| Dosya | İçerik |
| --- | --- |
| `~/.config/shift/servers.json` | Kayıtlı sunucular (parolalar dahil, **düz metin**) |
| `~/.config/shift/appearance` | Görünüm seçimi: `system`, `light` veya `dark` |
| `~/.config/shift/settings.json` | Ayarlar sayfasındaki tercihler, pencere/panel boyutları |

İndirilen dosyalar yerel panelde açık olan klasöre kaydedilir.

## Proje yapısı

```
src/
  main.rs            pencere, kenar çubuğu, alt panel, olay döngüsü, aktarım işleri
  engine.rs          FTP/FTPS (suppaftp) ve SFTP (ssh2) bağlantıları
  local_fs.rs        yerel klasör listeleme, çöp kutusu, klasör tarama
  settings.rs        settings.json okuma/yazma
  models.rs          ServerProfile, Protocol, FileItem
  server_store.rs    servers.json okuma/yazma
  ui/
    theme.rs         tasarım sistemi: açık/koyu palet, bileşen stilleri
    accent.rs        masaüstü vurgu rengi (XDG portal, GIO D-Bus)
    hosts.rs         Sunucular sayfası, hızlı bağlantı, düzenleme paneli
    explorer.rs      yerel/uzak dosya paneli (FilePane), sürükle-bırak, sağ tık menüsü
    settings_page.rs Ayarlar sayfası
    transfers.rs     Aktarımlar sekmesi
    log_page.rs      Günlük sekmesi
    widgets.rs       ortak bileşenler (diyaloglar, bildirim, form)
    icons.rs         simge adları
packaging/
  build-packages.sh  RPM, DEB ve AppImage üretir
  linux/             AppStream metainfo
data/
  logo/              ana logo (1568 px)
  icons/hicolor/     uygulama simgesi, 16–512 px
  icons/shift/       arayüz simgeleri (Phosphor)
  resources.gresource.xml
  com.ensignsoft.Shift.desktop
```

## Tasarım

Yerleşim Termius'tan esinlenir (kenar çubuğu, sunucu kartları, sağdan açılan düzenleyici); dosya ekranı klasik yerel/uzak iki panel düzenini kullanır. Renk paleti ve köşe yuvarlaklıkları quick-send'in `QsPalette`'inden, kart ve durum göstergeleri Kota'dan gelir. Tüm renkler `src/ui/theme.rs` içinde tek yerde tanımlıdır.

## Geliştirici araçları

Arayüzü masaüstü olmadan kontrol etmek için ortam değişkenleri:

| Değişken | Etki |
| --- | --- |
| `SHIFT_CSD=1` / `0` | Başlık çubuğunu uygulama mı, masaüstü mü çizsin (varsayılan: masaüstüne göre) |
| `SHIFT_SNAPSHOT=/yol.png` | Pencereyi (ve açık diyalogları) PNG olarak kaydedip çıkar |
| `SHIFT_SNAPSHOT_DELAY=ms` | Görüntü almadan önce bekleme (varsayılan 1500) |
| `SHIFT_ACTION=site-manager` | Açılışta bir eylem çalıştır (`site-manager`, `show-files`, `show-settings`, `toggle-log`, `show-transfers`, `toggle-panel`, `about`) |
| `SHIFT_AUTOCONNECT=0` | Açılışta N'inci kayıtlı sunucuya bağlan |
| `SHIFT_DUMP_TREE=1` | Bileşen ağacını boyutlarıyla stderr'e yaz |
| `SHIFT_DEBUG_UPLOAD=/yerel/yol` | Bağlanınca bu dosya/klasörü uzak dizine yükle (sürükle-bırakla aynı yol) |
| `SHIFT_DEBUG_DOWNLOAD=ad` | Bağlanınca uzak dizindeki bu öğeyi yerel klasöre indir |
| `SHIFT_DEBUG_MENU=local\|remote\|local-more\|remote-more` | Bağlanınca sağ tık veya "Diğer" menüsünü aç (snapshot `<yol>.menu0.png` olarak kaydeder) |
| `SHIFT_SETTINGS_TAB=behaviour` | Ayarlar penceresini bu sekmede aç (`appearance`, `behaviour`, `transfers`, `ftp`, `sftp`, `about`) |
| `SHIFT_DEBUG=1` | CSS ayrıştırma hatalarını ve sürükle-bırak olaylarını yaz |
| `SHIFT_DEBUG_DELAY_MS=12000` | `SHIFT_DEBUG_UPLOAD`'u bağlandıktan bu kadar sonra başlat |

`SHIFT_SNAPSHOT` verildiğinde uygulama ayrı bir süreç olarak açılır, çalışan Shift'e devretmez.

Gerçek sunucu verilerine dokunmadan denemek için: `XDG_CONFIG_HOME=/tmp/shift-test ./target/release/shift`

Test: `cargo test`

## Bilinen eksikler

- Parolalar `servers.json` içinde (`0600` izinleriyle) düz metin olarak saklanıyor (sistem anahtarlığı henüz kullanılmıyor).
- Aktarımlar tek oturum bağlantısı üzerinden sırayla yapılıyor; uzun bir aktarım sürerken uzak panelde gezinme aktarım bitince yanıt verir.
- Uzak panelden masaüstündeki dosya yöneticisine sürükleyip bırakma yok (yerel panele bırakın).
- Shift yalnızca dosya aktarımı yapar; SSH terminali yoktur (SFTP, SSH bağlantısını yalnızca dosya aktarımı için kullanır).
- Pencere köşe yarıçapı yalnızca başlık çubuğunu Shift çizdiğinde uygulanır.
- Arayüz yalnızca Türkçe.

## Lisans

Shift'in kendi lisansı henüz belirlenmedi.

Üçüncü parti:

- Arayüz simgeleri [Phosphor Icons](https://phosphoricons.com) — MIT Lisansı, bkz. `data/icons/shift/LICENSE-phosphor`.
- Dosya ve klasör simgeleri (kod/yapılandırma dosyaları, bilinen klasörler) [Material Icon Theme](https://github.com/material-extensions/vscode-material-icon-theme) — MIT Lisansı, bkz. `data/icons/material/LICENSE-material-icon-theme`. Belge, medya ve diğer dosyalarda masaüstünün kendi MIME simgeleri (ör. Adwaita) kullanılır.
- Anahtar (switch) tasarımı [Uiverse.io — vinodjangid07/moody-rabbit-65](https://uiverse.io/vinodjangid07/moody-rabbit-65) — MIT Lisansı, Copyright (c) vinodjangid07 (Vinod Jangid); GTK'ya uyarlanmış hali `src/ui/theme.rs` içinde.
