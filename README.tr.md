<div align="center">

<img src="assets/logo.png" alt="RustyTwinkles logosu" width="96" height="96" />

<h1>RustyTwinkles</h1>

<p>
  <strong>Windows 10/11 için yerel Rust parlaklık ve kontrast sistem tepsisi kontrolcüsü.</strong><br />
  Kaybolan laptop ekranlarını ve uyku sonrası kopan harici DDC/CI monitörleri tek bir ~1.6 MB taşınabilir <code>.exe</code> içinde kalıcı olarak çözer.
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest"><img src="https://img.shields.io/badge/s%C3%BCr%C3%BCm-v0.1.7-4CC2FF?style=flat-square" alt="Sürüm v0.1.7" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0067C0?style=flat-square" alt="Windows 10 / 11" />
  <img src="https://img.shields.io/badge/boyut-~1.6%20MB-2ea043?style=flat-square" alt="Boyut ~1.6 MB" />
  <img src="https://img.shields.io/badge/dil-Rust-dea584?style=flat-square" alt="Rust ile geliştirildi" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MIT-8b949e?style=flat-square" alt="MIT Lisansı" /></a>
  <a href="https://rustyard.store/apps/twinkle-rs/"><img src="https://rustyard.store/badge.svg" alt="Rustyard'da listelendi"></a>
</p>

<p>
  <a href="README.md">English</a> &middot; <strong>Türkçe</strong>
</p>

<p>
  <a href="https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest">
    <img src="https://img.shields.io/badge/%C4%B0ndir-RustyTwinkles.exe%20(v0.1.7)-0067C0?style=for-the-badge" alt="RustyTwinkles.exe (v0.1.7) İndir" />
  </a>
</p>

</div>

<p align="center">
  Xander Frangos'un <a href="https://github.com/xanderfrangos/twinkle-tray">Twinkle Tray</a> uygulamasının yerel Rust yeniden yazımıdır. Ayrıntılar için <a href="NOTICE.md">NOTICE</a> dosyasına bakın.
</p>

---

## Ekran Görüntüleri

<table align="center">
  <tr>
    <td align="center" valign="top">
      <img src="assets/screenshots/main-dark.png" alt="Ana Panel (Koyu Tema)" width="320" /><br />
      <sub><strong>Ana Panel (Koyu)</strong> &mdash; Dahili WMI + harici DDC/CI ekranlar</sub>
    </td>
    <td align="center" valign="top">
      <img src="assets/screenshots/main-light.png" alt="Açık Tema" width="320" /><br />
      <sub><strong>Açık Tema</strong> &mdash; Yerel Windows 11 Açık / Koyu / Sistem teması</sub>
    </td>
  </tr>
  <tr>
    <td align="center" valign="top">
      <img src="assets/screenshots/contrast-dark.png" alt="Açılabilir DDC/CI Kontrast" width="320" /><br />
      <sub><strong>Açılabilir DDC/CI Kontrast</strong> &mdash; Monitör bazlı VCP 0x12 ve ipuçları</sub>
    </td>
    <td align="center" valign="top">
      <img src="assets/screenshots/settings-dark.png" alt="Ayarlar penceresi" width="320" /><br />
      <sub><strong>Ayarlar Penceresi</strong> &mdash; Windows 11 tarzı kategoriler: Genel, Zamanlama, Ön ayarlar, Uygulama profilleri, Boşta karartma</sub>
    </td>
  </tr>
</table>

---

## Neden `RustyTwinkles`?

Windows'ta laptop + harici monitör kurulumlarında parlaklık araçları iki kronik soruna takılır: dahili laptop ekranı listeden kaybolur ya da harici DDC/CI monitörler uyku/tak-çıkar sonrasında yanıt vermeyi bırakır. `RustyTwinkles`, ikisini de kökten çözmek için saf Rust + Win32 ile sıfırdan yazıldı:

- **Dahili laptop ekranları (WMI + LCD IOCTL):** `DisplayConfig` yollarını ve `WmiMonitorBrightness.InstanceName` kimliklerini normalleştirir, `WmiSetBrightness` için doğru `VT_I4`/`VT_UI1` COM tiplerini kullanır, eşleşmeyen aktif panelleri korur ve gerektiğinde `\\.\LCD` IOCTL yedeğine geçer.
- **Harici monitörler (DDC/CI):** Uyku sonrası bayatlayacak `PHYSICAL_MONITOR` tutamaçlarını önbelleğe almaz; her işlemde RAII korumalı taze tutamaç açar, geçici I2C hatalarını üstel bekleme ve hız sınırlamayla yeniden dener, `WM_DISPLAYCHANGE` / `WM_POWERBROADCAST` / `WM_DEVICECHANGE` olaylarıyla otomatik toparlanır.

| Özellik | Twinkle Tray (Electron) | `RustyTwinkles` (Yerel Rust) |
| :--- | :--- | :--- |
| **Bellek / Boyut** | ~150 MB RAM &middot; ~200 MB kurulum | **~5 MB RAM &middot; ~1.6 MB tek `.exe`** |
| **Arayüz Motoru** | Electron / Chromium | **Win32 + Direct2D1 + DirectWrite** |
| **Laptop WMI Algılama** | Kimlik uyuşmazlığında ekranı kaçırabilir | **Normalleştirilmiş DisplayConfig + WMI + `\\.\LCD` yedek** |
| **DDC/CI Uyku / Tak-Çıkar** | Uyku sonrası bayat tutamaç kopması | **Taze RAII tutamaçlar + yeniden deneme + canlı izleyici** |
| **Kontrast Kontrolü** | Sınırlı / genel | **Monitör bazlı açılabilir DDC/CI kontrast (`0x12`)** |
| **Tepsi Tekerlek Kontrolü** | Temel genel kaydırma | **Kilitsiz kanca, orta tık hedef döngüsü, `Ctrl+1..9 + Tekerlek`** |
| **Saat Bazlı Zamanlama** | Var | **Doğrudan `SS:DD` + `%` kuralları (elle değişimle çakışmaz)** |

---

## Kontroller ve Kısayollar

| Girdi | İşlem |
| :--- | :--- |
| **Tepsi simgesine sol tık** | Parlaklık panelini açar veya kapatır |
| **Tepsi simgesine sağ tık** | Bağlam menüsü (Aç, Yenile, Bağla/Ayır, Ayarlar, Çıkış) |
| **Tepsi simgesine orta tık** | Kaydırma hedefini değiştirir (`Tüm Ekranlar -> Monitör 1 -> Monitör 2 -> ...`) |
| **Tepsi simgesi üzerinde tekerlek** | Paneli açmadan aktif hedefin parlaklığını adım adım değiştirir |
| **`Ctrl + 1..9` + Tekerlek** | Bağlı moddan bağımsız olarak doğrudan belirli bir monitörü ayarlar |
| **Klavye (`Tab`, Ok tuşları, `Esc`)** | Kaydırıcılar, düğmeler ve zamanlama girişleri arasında tam klavye gezinmesi |

---

## Hızlı Başlangıç

1. [Son Sürüm](https://github.com/SalihEfeTosunBayraktar/RustyTwinkles/releases/latest) sayfasından **`RustyTwinkles.exe`** dosyasını indirin.
2. İstediğiniz herhangi bir klasörden doğrudan çalıştırın &mdash; kurulum, çalışma zamanı veya ek DLL gerekmez.
3. İsteğe bağlı: Ayarlar'dan **Windows ile otomatik başlat** seçeneğini açın (`HKCU\...\Run`). Kullanıcı ayarları `%APPDATA%\RustyTwinkles\settings.json` dosyasında saklanır.
   `twinkle-rs` sürümünden geçiş: ayarlar ve otomatik başlatma kaydı ilk açılışta otomatik taşınır (eski klasöre dokunulmaz).
4. İsteğe bağlı komut satırı donanım taraması:

```powershell
.\RustyTwinkles.exe --probe
```

---

## Kaynaktan Derleme

Windows 10/11 ve Rust (MSVC araç zinciri) gerektirir:

```powershell
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Çıktı dosyası: `target\release\RustyTwinkles.exe`

---

## Mimari

```text
src/
  model/     # Alan modelleri (MonitorInfo, BrightnessLevel, UserSettings, AppError)
  config/    # Gömülü TOML varsayılanları + isteğe bağlı disk geçersiz kılmaları (app, theme, TR/EN)
  ports.rs   # Bağımlılık enjeksiyonu trait'leri (DisplayBackend, SettingsRepository, AutostartGateway, Clock)
  backend/   # Win32 DisplayConfig, COM WMI, LCD IOCTL, DXVA2 DDC/CI, güç/tak-çıkar izleyicisi
  service/   # BrightnessCoordinator, TimeOfDayScheduler, WindowsAutostartGateway, FileSettingsRepository
  ui/        # Win32 açılır panel, Direct2D1/DirectWrite çizici, Fluent simgeler, tepsi tekerlek kancası, işçi
```

## Teşekkür

- Xander Frangos'un [Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) projesi (MIT). RustyTwinkles'in fikri ve kullanıcıya dönük davranışı bu projeden gelir. Beğendiyseniz özgün projeye yıldız verin.
- Ön ayar simgeleri Microsoft'un [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons) projesinden alınmıştır (MIT).

## Lisans

[MIT Lisansı](LICENSE) ile lisanslanmıştır.
