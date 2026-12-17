# WinCore X Lite — Aşama 5: Uygulama Öncesi Teknik Yol Haritası

**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** 5 — Uygulama Öncesi Teknik Yol Haritası  
**Tarih:** 13 Aralık 2026  
**Rapor yolu:** `reports/lite_stage5_implementation_roadmap.md`  

**Kısıtlama:** Sadece rapor oluştur. Kod değiştirilmez, sürücü/servis yüklenmez, internetten dosya indirilmez, mevcut motor dosyaları değiştirilmez, test silinmez/atlanmaz, BAT/CMD kullanılmaz, WinCore X ana projesine dokunulmaz, commit/push/release yapılmaz.

---

## 1. Lisans/Dağıtım Seçeneği Karşılaştırması ve Öneri

Aşama 4'ün `6.2` bölümünde tanımlanan üç dağıtım seçeneği incelendi. Her biri proje büyüklüğü, lisans uyumu ve kullanıcı deneyimi açısından değerlendirilmiştir.

| Seçenek | Açıklama | Avantaj | Dezavantaj | Önerilirlik |
|---------|----------|---------|------------|-------------|
| **GitHub'a dahil etme** | Motor dosyaları repoya eklenir | Repo içinde tek bir yer; kolay versiyon kontrolü | Repo büyür (100+ MB); bol-van/ValdikSS lisans uygunluğu sorunlu; dağıtım için `source build` gerekir | ❌ Uygun değil — lisans belirsizliği ve repo boyutundan kaynaklı |
| **Kurulum sırasında indirme** | NSIS kurucusu motor dosyalarını indirir | Repo temiz; kullanıcı en güncel sürümü alır; offline kurulum desteklenmez | Ağ bağlantısı gerekli; offline kurulum impossible; her kurulumda indirme süresi | ✅ **ÖNERİLEN** — denge en iyidir; lisans kontrolü yapılabilir; WinCore X kodu ayrı tutulabilir |
| **Portable yan paket** | Motor dosyaları ayrı zip olarak dağıtılır | Kullanıcı seçimi; zip çok küçük; aynı zamanda kullanılır | İki indirme (ana uygulama + paket); karmaşık sürüm yönetimi; kullanıcı yanlışlıkla eskı sürümünü kullanabilir | ⚠️ Uygun — ancak kullanıcı deneyimi indirme seçeneğinden daha kötü |

### Öneri: **Kurulum sırasında indirme (Seçenek 2)**

Neden:
- WinCore X Lite kod repo'su temiz kalır (lisans uyumluluğu sorunu duymaz)
- Lisans doğrulaması kurulum sihirbazı içinde yapılabilir (her ikili dosya için SHA-256 + Authenticode imza)
- Kullanıcı en güncel motor sürümünü alır
- Offline mod Supported değildir ama bu, DPI motorları için riskli bir özellik olabilir (güncel olmayan sürücüler güvenlik açığı oluşturur)
- NSIS install script'i içinde `winws2.exe` / `goodbyedpi.exe` indirme adımı eklenebilir

**Lisans ayırtımı gereklidir:** Dağıtım sırasında şuraya dikkat edilmelidir:
- WinCore X Lite kendi kodları (proje lisansı)
- Zapret2 / GoodbyeDPI (upstream lisansı, koddan bağımsız — L dosyaları eklenebilir ama çalıştırılabilenler CCR'yi gerektirir)
- WinDivert (sürücü lisansı)
- Tauri/React/Windows-sys (zaten bağımlılık listesinde)

---

## 2. Uygulama Adımlı Sıralama ve Bağımlılıkları

Aşağıdaki adımlar `Stage 4`'ün 8. bölümündeki sıralamaya dayanarak, bilinen bağımlılıklara ve risk faktörlerine göre yeniden düzenlenmiştir. Her adım için değişecek dosyalar, yapılacak işler ve doğrulama kriterleri belirtilmiştir.

### Önerilen Sıralama

| Adım | Açıklama | Öncelik | Bağımlılık | Değişecek Dosyalar |
|------|----------|---------|------------|-------------------|
| 1 | Upstream Zapret2/GoodbyeDPI sürümünü seç ve sabitle | Yüksek | Yok | `src-tauri/dpi-module/src/config.rs` (sabitleme), `tauri.conf.json` (resource plan) |
| 2 | Lisans uygunluğu değerlendir (upstream lisansları oku) | Yüksek | Adım 1 | `reports/` klasörü (dokümantasyon), `license.txt` (mevcut) |
| 3 | `tauri.conf.json` resources yapılandırmasını finalize et | Yüksek | Adım 1 | `src-tauri/tauri.conf.json` |
| 4 | `GoodbyeDPIMotor` implementasyonunu Rust koduna ekle | Orta | Adım 1, 2 | `src-tauri/dpi-module/src/goodbyedpi.rs` (YENİ), `src-tauri/dpi-module/src/lib.rs` (güncelleme) |
| 5 | `Zapret2Motor::baslat()` false-positive'ını düzelt | Yüksek | Adım 1 | `src-tauri/dpi-module/src/zapret2.rs` (güncelleme) |
| 6 | WinDivert DLL/SYS ve SCM driver durumu doğrulaması ekle | Yüksek | Adım 1 | `src-tauri/dpi-module/src/zapret2.rs` (güncelleme), `src-tauri/dpi-module/src/validator.rs` (güncelleme) |
| 7 | SHA-256 / Authenticode imza doğrulama ekle | Yüksek | Adım 1 | `src-tauri/dpi-module/src/validator.rs` (güncelleme) |
| 8 | UAC akışını `run_elevated` kalıbına entegre et | Yüksek | Adım 1 | `src-tauri/src/powershell.rs` (güncelleme - sadece ekstra check ekle) |
| 9 | Frontend wrapper'ları ve UI sayfası ekle | Orta | Adım 4, 5 | `src/lib/api.ts` (güncelleme), `src/pages/DpiPage.astro` (YENİ), `src/store/dpi.ts` (YENİ) |
| 10 | Gerçek Windows masaüstü test senaryolarını doğrula | Krit | Adım 1-9 tamamlanmış olmalı | Test komut dosyaları (yapılmayacak, plan) |

**Not:** Adım 10 (gerçek Windows testleri) bu rapor kapsamında yapılmayacak; ancak test senaryoları `Stage 4` raporundaki `7.2` bölümüyle tutarlı olarak belgelenmiştir.

---

## 3. Adım Ayrıntıları

### Adım 1: Upstream Zapret2/GoodbyeDPI sürümünü seç ve sabitle

**Amaç:** Kullanılacak sürümleri sabitleyip sürüm kontrolü yapmak.

**Değişecek dosyalar:**
- `src-tauri/dpi-module/src/config.rs` — `DEFAULT_ZAPRET_EXECUTABLE`, `DEFAULT_GOODBYEDPI_EXECUTABLE`, `DEFAULT_ZAPRET_DRIVER_PATH`, `DEFAULT_GOODBYEDPI_PATH` sabitlerini gerçek sürüm yollarıyla güncelleme.

**Yapılacak iş:**
- Resmi `https://github.com/bol-van/zapret2` releases sayfasından son stabil x64 build'u indirme bilgisi kaydedilmesi (bu aşamada dosya indirilmez, sadece URL ve checksum notları eklenir).
- `https://github.com/ValdikSS/GoodbyeDPI` releases sayfasından son stabilized build'un sürüm numarası ve SHA-256 notu kaydedilmesi.
- `config.rs` sabitlerine karşılık gelen yollar sabitlenir: `\\Program Files\\WinCore X\\xecdi` (Zapret2 driver klasörü) ve `\\Program Files\\GoodbyeDPI` (GoodbyeDPI klasörü).

**Doğrulama kriterleri:**
- `cargo check` hata içermez.
- `config.rs` sabitleri, indirilecek sürümlerle tutarlı görünür.
- `SHA-256` hash'ler `reports/` klasörüne not olarak kaydedilir.

**Bilinmeyen / doğrulanmamış:**
- Gerçek upstream sürümler incelenmedi (bu aşamada sadece plan).
- Lisans uyumluluğu henüz kontrol edilmemiş.
