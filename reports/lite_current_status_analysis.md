# WinCore X Lite — Mevcut Durum Analizi Raporu

**Hazırlanma tarihi:** 13 Aralık 2026  
**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** Yalnızca analiz ve raporlama. Kaynak kod, test, yapılandırma, kayıt defteri veya Git’de hiçbir değişiklik yapılmadı.  
**Rapor yolu:** `reports/lite_current_status_analysis.md`

---

## 1. Projenin genel durumu

WinCore X Lite, Windows 10/11 için hafif bir PC iyileştirici ve bellek temizleme aracıdır. Tauri 2 (Rust backend) + React 19 + Tailwind 4 frontend ikilisi kullanıyor. Mevcut sürüm **0.0.8** (`package.json` ve `Cargo.toml` beide). Depoda `.git` yok (Git reposu değil).

Uygulama şunları içerir:
- Sistem anlık görüsü (RAM, disk, CPU, sağlık skoru, çalışma süresi)
- Gereksiz dosya temizleme (yedekli/geri alınabilir Karantin, Kurulum Koruması)
- Bellek temizleme (`EmptyWorkingSet` ile çalışma kümesi daraltma)
- Özel tepsi (tray) entegrasyonu ve Win32 pencere döngüsü
- Otomatik başlatma (`HKCU\Run` kayıt defteri)
- Koyu/açık tema ve Türkçe/İngilizce dil desteği
- Özelleştirilmiş, çerçevesiz başlık çubuğu

**Durum özeti:** Kod derleniyor ve birim/entegrasyon testleri geçiyor, NSIS kurucu dosyası var, ancak pencere kabuğu (kapatma, sürükleme, konumlandırma), durum kalıcılığı (tema/dil/her zaman üstte), minimize-to-tray ve DPI/Zapret2-GoodbyeDPI entegrasyonları üretime hazır değil. Çoğu özellik kod seviyesinde doğrulandı; gerçek Windows masaüstü arayüzü testi henüz yapılmadı.

---

## 2. Son yapılan işlemler (kronolojik)

1. **Temel uygulama (v0.0.8):** Temizleme, bellek, masaüstü panosu, ayarlar sayfaları; özel tepsi; otomatik başlatma; sistem telemetrisi.
2. **Aşama 4 — Pencere, tepsi ve ekran uyumu (12.12.2026):** Kaynak ve otomatik testler başarılı; gerçek Windows GUI etkileşimi doğrulanmadı (`reports/wincorex_lite_window_tray.md`).
3. **Aşama 5 — PC Hızlandırma modülü:** Temizleme ön izlemesi (dry-run), başlangıç uygulama ekranı, otomatik başlatma kayıt defteri düzeltmesi, panoda CPU, bellek temizleme (`EmptyWorkingSet`). Testler: 44 birim + 24 entegrasyon + 56 dpi-module; `npm run build` ve `cargo check` geçti (`reports/wincorex_lite_stage5_pc_acceleration.md`).
4. **Hata düzeltmeleri (FIX_REPORT / FINAL_SUMMARY / Abschlussbericht):**
   - `src/lib/i18n.tsx` — bozuk satır kaldırıldı (TS1136 build hatası giderildi; `fix_i18n.py`)
   - `src/components/ConfirmProvider.tsx` — 30 saniyelik Promise zaman aşımı, doğru çözümleme/reddet sarmalama
   - `src/pages/CleanupPage.tsx` — `runCleanup` yeniden yapılandırıldı; durum her zaman sıfırlanıyor
   - `src-tauri/src/lib.rs` — X düğmesi davranışı `close_to_tray` tercihine bağlandı (kapalıysa tam çıkış, açıksa tepsi)
5. **Aşama 6 — Zapret2 entegrasyonu:** ENGELLENDİ. Çalıştırılabilir/WinDivert dosyaları yok, başlatma profili eksik (`reports/wincorex_lite_stage6_zapret2.md`).
6. **Aşama 7 — GoodbyeDPI:** İskelet seviyesinde; motor veya runtime yok, tamamlanmadı (`reports/wincorex_lite_stage7_goodbyedpi.md`).
7. **NSIS kurucu derlendi:** `src-tauri\target\release\bundle\nsis\WinCore X Lite_0.0.8_x64-setup.exe`, 1.17 MiB, 10.12.2026.
8. **UI/UX kapsamlı denetimi (bu oturum):** 49 bulgu (4 kritik, 15 yüksek, 23 orta, 6 düşük, 1 bilgi) — `C:\Users\DedXecs\.opencode\plan\wincorex_lite_ui_ux_audit.md`.
9. **Windows Entegrasyonu denetimi (bu oturum):** 22 bulgu — `C:\Users\DedXecs\.opencode\plan\wincorex_lite_windows_integration_audit.md`.

---

## 3. Tamamlanan geliştirmeler

| # | Özellik | Durum | Kaynak / kanıt |
|---|---------|-------|----------------|
| 1 | X düğmesi kapatma davranışı (`close_to_tray`) | ✅ Kod seviyesinde tamamlandı | `lib.rs:151-163` |
| 2 | Önizleme (dry-run UI) kaldırıldı | ✅ Kaldırıldı | `CleanupPage.tsx` (şu anki sürümde yok) |
| 3 | i18n build hatası giderildi | ✅ Build geçiyor | `i18n.tsx`, `fix_i18n.py` |
| 4 | Temizleme UI donması giderildi | ✅ Promise zaman aşımı + try/catch/finally | `ConfirmProvider.tsx`, `CleanupPage.tsx` |
| 5 | Tepsi Göster/Gizle/Çıkış | ✅ Kayıtlı | `tray.rs`, `lib.rs:92-98` |
| 6 | Tek örnek başlatma (single instance) | ✅ Kayıtlı | `lib.rs:92-98` |
| 7 | Otomatik başlatma (HKCU Run) | ✅ Kod seviyesinde | `storage.rs:348-364` |
| 8 | Kapatıldığında gizle | ✅ Kod seviyesinde | `lib.rs:151-163` |
| 9 | Her zaman üstte kaydı | ✅ Kaydetme anında uygulanıyor | `lib.rs:233-243` |
| 10 | Temizleme yedekleme/geri alma | ✅ Kod seviyesinde | `cleanup.rs:508-532, 868-924` |
| 11 | Bellek temizleme | ✅ Kod seviyesinde | `system.rs:656-699` |
| 12 | Sistem panosu (RAM/disk/sağlık) | ✅ Kod seviyesinde (5 sn poll) | `SystemDashboard.tsx`, `system.rs:132-160` |
| 13 | NSIS kurucu (x64, 0.0.8) | ✅ Derlendi | `...\bundle\nsis\WinCore X Lite_0.0.8_x64-setup.exe` |
| 14 | Test paketi (44+24+56 test) | ✅ Tümü geçiyor | `cargo test` |

---

## 4. Açık sorunlar

Her sorun şu kategorilerden birinde sınıflandırıldı:
- **Çözüldü ve doğrulandı:** Kod düzeltilmiş, derleme/testten geçmiş.
- **Çözüldü ancak doğrulanmadı:** Kod değişikliği yapılmış ancak gerçek Windows GUI'de denenmemiş.
- **Devam ediyor:** Çalışmaya devam eden, kısmen tamamlanmış çalışma.
- **Henüz uygulanmadı:** Özellik planlanmış veya işaretlenmiş ancak kodda yok.
- **Kanıt yetersiz:** İddia var ama mevcut kaynakta doğrulama yok.

### Kritsel (CRITICAL)

| ID | Sorun | Sınıflandırma | Dosya ve satır | Özet |
|----|-------|---------------|----------------|------|
| W-01 | X düğmesi işlemiyor (`window_close` kayıtlı değil) | Devam ediyor / Kayıt eksik | `TitleBar.tsx:27-29`, `api.ts:66`, `lib.rs:167-182` | X'e tıklandığında hiçbir şey olmuyor; konsola hata düşer |
| W-02 | Pencere sürüklenemiyor (çerçevesiz) | Devam ediyor | `TitleBar.tsx:11`, `styles.css:125-132`, `tauri.conf.json:26` | Taşıma alanı bağlanmamış |
| W-03 | Fiziksel/mantıksal birim karışımı → >%100 DPI'de ekran dışı konum | Devam ediyor | `lib.rs:74-85` | 125%+ ölçeklemeyle pencere sağ/alt kenarı dışına düşebilir |
| W-07 | Sabit 664 px yükseklik; 768p ekranlarda kırpılma riski | Devam ediyor | `tauri.conf.json:17-25` | Yeniden boyutlandırılamıyor, taşınamıyor |

### Yüksek (HIGH)

| ID | Sorun | Sınıflandırma | Dosya ve satır | Özet |
|----|-------|---------------|----------------|------|
| W-04 | Minimize tuşu yok (UI'da) | Devam ediyor | `TitleBar.tsx:22-31`, `api.ts:64` | `window_minimize` komutu kayıtlı değil |
| W-05 | Minimize-to-tray etkisiz (sadece --autostart) | Devam ediyor | `lib.rs:124-127,145-166`, `i18n.tsx:15` | Normal küçültme gizlemiyor; etiket yanlış |
| W-06 | Her zaman üstte her başlangıçta sıfırlanıyor | Devam ediyor | `lib.rs:118-119`, `lib.rs:241` | Tercih kaydı başlangıçta uygulanmıyor |
| W-08 | Tepsi simge/durum güvenilir değil | Devam ediyor | `tray.rs:130-249`, `lib.rs:136-141,160` | Genel simge, Türkçe sabit menü, hata yok sayılıyor, çıkışta simge silinmiyor |
| G-1 (önceki rapor) | Global işlem kilidi işlemleri serileştiriyor | Devam ediyor | `lib.rs:20-31,194-234`, `error.rs:52-57` | Uzun temizlik sırasında diğer komutlar "busy" alıyor |
| G-2 (önceki rapor) | İşlem durumu/İlerleme/İptal API'si yok | Devam ediyor | `CleanupPage.tsx:27-33`, `MemoryPage.tsx:22-26`, `api.ts:42-59` | Kullanıcı ilerleme göremiyor, iptal edemiyor |

### Orta (MEDIUM)

| ID | Sorun | Sınıflandırma | Dosya ve satır | Özet |
|----|-------|---------------|----------------|------|
| W-10 | PowerShell stderr yakalanamıyor | Devam ediyor | `powershell.rs:303-312` | `stderr` her zaman boş; hata teşhiti zayıf |
| W-11 | UAC/yönetici akışı DPI'de eksik | Devam ediyor | `lib.rs:316-337`, `zapret2.rs:152-165` | Çağırandan boolean geliyor, backend gereklilik türetilmiyor |
| W-12 | Windows bildirimi yok | Henüz uygulanmadı | (repo genelinde yok) | Temizleme/bitti/tepsi-gizle bildirimi yok |
| W-13 | Otomatik başlatma sadece HKCU, hata sessiz | Devam ediyor | `storage.rs:339-343,348-364`, `installer-hooks.nsh:5` | Kayıt yazma hatası yutuluyor |
| W-14 | DPI/Zapret2 iskelet seviyesinde | Henüz uygulanmadı | `dpi-module/*`, `lib.rs:275-279` | `zapret.exe` paketli değil, sürücü yok, doğru başarı sinyali yok |
| W-15 | Windows servisi yok | Henüz uygulanmadı | `main.rs:3-5` | Oturum çıkışında devam etmiyor |
| W-17 | WebView2 sessiz indirme | Devam ediyor | `tauri.conf.json:59-61` | Ağsız/yönetilen makinelerde çalışma riski |
| W-18 | Hata yönetimi boşlukları | Devam ediyor | `error.rs`, `storage.rs:339-343`, `SystemDashboard.tsx:74-79` | Genel/sessiz hatalar |

### Düşük (LOW)

| ID | Sorun | Sınıflandırma | Dosya ve satır | Özet |
|----|-------|---------------|----------------|------|
| W-16 | Servis konağı yok | Henüz uygulanmadı | `main.rs:3-5` | |
| W-09 (UI/UX'den) | Dashboard 5 sn'de bir görünmez oluyor | Devam ediyor | `SystemDashboard.tsx:69-89` | Her poll'de `null` dönüp yeniden monte oluyor |

### Bilgi (INFO)

| ID | Sorun | Sınıflandırma | Dosya ve satır | Özet |
|----|-------|---------------|----------------|------|
| W-19 | Eski aşama raporlarıyla mevcut kaynak uyuşmuyor | Kanıt yetersiz | `reports/wincorex_lite_stage5_pc_acceleration.md` vs. `src/pages/` | `StartupPage.tsx` ve ön izleme UI'ı mevcut kaynakta yok; `scripts/package-portable.ps1` yok |

---

## 5. Test sonuçları

Otomatik testler (bu oturum çalıştırıldı, kaynak/değişiklik yok):

| Test grubu | Sonuç |
|------------|-------|
| `tsc --noEmit` | ✅ 0 hata |
| `cargo test` (ana kutu) | ✅ 44 birim + 24 entegrasyon, 0 başarısız |
| `cargo test` (dpi-module) | ✅ 56 test, 0 başarısız |
| `cargo check --release` | ✅ 14 mevcut uyarı, yeni yok |
| `npm run build` | ✅ 1672 modül (daha önceki raporlar) |
| NSIS kurucu | ✅ 1.17 MiB, 0.0.8 x64 |

**Önemli kısıtlama:** Gerçek Windows masaüstü arayüzü testi (pencere oluşturma, tepsi tıklaması, X düğmesi, minimize, DPI ölçekleme, kayıt defteri yazma, UAC) **yapılmadı**. Tüm pencereli/tepsi/çalışma-zamanı davranışları kod seviyesinden çıkarılmıştır ve "gerçek Windows ortamında doğrulanmadı" olarak işaretlenmelidir.

---

## 6. Paketleme ve sürüm durumu

- **Sürüm:** 0.0.8 (`package.json`, `Cargo.toml`)
- **Kurucu:** `src-tauri\target\release\bundle\nsis\WinCore X Lite_0.0.8_x64-setup.exe` (1.17 MiB, 10.12.2026)
- **Kurucu türü:** NSIS, per-machine, sessiz WebView2 önyükleyici, Türkçe/İngilizce dil seçici
- **Kaldırma kancası:** `installer-hooks.nsh` — HKCU Run değerini siler; ayar/geçmiş koruma seçeneği sunar
- **Portable paketleme:** `package.json:15` `scripts/package-portable.ps1`'e işaret ediyor ama `scripts/` dizini yok → bu komut çalışmaz
- **Git:** Repo yok; commit/push/tag yapılmadı
- **Kurucu hangi kaynaktan üretildi:** 0.0.8 kaynakından; `cargo check` ve `npm run build` geçtiği belirtiliyor

---

## 7. Güvenlik ve mimari değerlendirme

**Güçlü yanlar:**
- PowerShell komut beyaz listesi, `&&`/`||` temizleme, `CREATE_NO_WINDOW`, zaman aşımı (`powershell.rs`)
- Yükseltilmiş çalışma (RunAs) ve UAC iptal tespiti (hata 1223) (`powershell.rs:166-264`)
- Temizleme doğrulama kapısı, geri dönüşüm kutusu yedekleme reddi, yedek kökü sınırı denetimi (`cleanup.rs`, `storage.rs`)
- API hata yapısı (`ApiError`: kod, mesaj, ayrıntı, `admin_required`, `uac_cancelled`) (`error.rs`)
- CSP kısıtlaması (`tauri.conf.json:35`)

**Güvenlik/mimari açıkları:**
- Altı frontend API metodu (`window_close`, `window_minimize`, `window_toggle_maximize`, `window_set_always_on_top`, `updaterConfig`, `openExternalUrl`) Rust tarafında kayıtlı değil (`api.ts:61-68` vs `lib.rs:167-182`)
- Global tek işlem kilidi, ayrıntılı işlem/task durumu yok
- Tepsi simge/kayıt hataları yutuluyor; genel Windows simgesi kullanılıyor
- DPI modülü runtime dosyası, hash/imza doğrulama ve WinDivert durumu yok
- Yerelleştirme eksikleri: İngilizce UI'da Türkçe kalıntılar, eksik çeviri anahtarları

---

## 8. Öncelik sırasına göre yapılacaklar

**P0 — Sürüm engelleicileri (dağıtım öncesi):**
1. X düğmesi komutunu registros et / `window_close` uygula (`TitleBar.tsx`, `api.ts`, `lib.rs`)
2. Çerçevesiz pencere sürükleme alanı ekle (`TitleBar.tsx`, Tauri `data-tauri-drag-region`)
3. Fiziksel/mantıksal konum birimi düzeltmesi, %100+ DPI doğrulaması (`lib.rs:41-85`)
4. Dashboard poll sırasında görünmez olma sorununu düzelt (`SystemDashboard.tsx`)
5. Frontend-Rust komut sözleşmesini mutabık kila (eksik altı komutu kaydet veya kaldır)

**P1 — Yüksek etki:**
6. Minimize tuşu ve gerçek minimize-to-tray davranışı
7. Başlangıçta tema/dil/her zaman üstte kalma tercihlerini uygula
8. Gerçek modal (onay dialogu) erişilebilirlik ve `impact`/yedek sözleşmesi
9. Temizleme işlemi için ilerleme/yükleme göstergesi
10. i18n eksik anahtarları tamamla (backend etiketleri de dahil)
11. Tepsi simgesi, menü yerelleştirme, çıkışta simge temizliği

**P2 — Tutarlılık ve çarpan:**
12. Token temizliği, kontrast, yazı tipi ölçeği; tasarım sistemini tekilleştir
13. PowerShell stderr yakalama, global kilidi kaynak bazlı kilitle değiştir
14. Erişilebilirlik taraması (aria-label, focus-visible, role)
15. Kullanılmayan CSS/bileşen/API temizliği

**P3 — İyileştirmeler:**
16. Bildirimler (toast), sistemi kilitli çalışma durumu geri bildirimi
17. Dry-run ön izleme UI'sı, sağlık ayrıntıları, sürüm ekranı
18. Windows hizmeti/offline kurucu kararı

---

## 9. Önerilen bir sonraki geliştirme aşaması

**Pencere kabuğu ve durum kalıcılığı (P0+P1) odaklı bir düzeltme turu.**  
Amaç: uygulamayı kapatılabilir, taşınabilir ve küçük ekranlarda kullanılabilir hale getirmek; tema, dil ve her zaman üstte ayarlarını kalıcı kılmak; minimize-to-tray'ı gerçekten çalıştırmak. Bu tur bittikten sonra yalnızca gerçek Windows masaüstü testi ile kabul denetimi yapılmalı. DPI/GoodbyeDPI motoru runtime dosyası, imza doğrulama ve UAC akışı olmadan **asla çalıştırılabilir olarak sunulmamalı** (Aşama 6/7 engeli devam eder).

---

### Sınıflandırma özeti

| Sınıf | Adet |
|-------|------|
| Çözüldü ve doğrulandı | 14 (tablo 3) |
| Çözüldü ancak doğrulanmadı | 0 (GUI testi yapılmadı) |
| Devam ediyor | 16 (W-01..W-08, W-10, W-11, W-13, W-17, W-18, W-09, G-1, G-2) |
| Henüz uygulanmadı | 4 (W-12, W-14, W-15, W-16) |
| Kanıt yetersiz | 1 (W-19) |

---

### Kısıtlamalar ve uyarılar

Bu rapor salt okunur kaynak incelemesiyle hazırlanmıştır. Gerçek Windows ortamında doğrulanmayan her şey açıkça işaretlenmiştir. Kurucu dosyasının varlığı, kodun derlenip paketlendiğini gösterir, ama çalışan uygulamadaki davranışı garantilemez. Rapor tamamlandı; yeni geliştirme aşamasına kendiliğinden geçilmedi.

**Rapor yolu:** `C:\Users\DedXecs\Desktop\WinCore X Lite\reports/lite_current_status_analysis.md`
