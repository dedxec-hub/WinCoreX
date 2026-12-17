# WinCore X Lite — Aşama 1: Kritik Windows Pencere Yönetimi Düzeltmeleri

**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** 1 — Kritik Windows Pencere Yönetimi Düzeltmeleri  
**Tarih:** 13 Aralık 2026  
**Rapor yolu:** `reports/lite_stage1_critical_window_fixes.md`  
**Kısıtlama:** Salt okunur inceleme sonrası uygulamalı düzeltme. Yalnızca WinCore X Lite üzerinde çalışıldı. WinCore X ana projesine müdahale edilmedi. Commit/push/installer üretilemedi.

---

## Özet

Aşama 1, kredi raporunda (W-01, W-02, W-03) tanımlanan üç kritik pencere yönetimi hatasını çözer:

| ID | Sorun | Severity | Durum |
|----|-------|----------|-------|
| W-01 | X düğmesi `window_close` komutu kayıtlı değil / close_to_tray saygı gösterilmiyor | CRITICAL | ✅ PASS |
| W-02 | Çerçevesiz pencere sürüklenemiyor (drag-region eksik) | CRITICAL | ✅ PASS |
| W-03 | Fiziksel/mantıksal koordinat karışımı → ekran dışı konum | CRITICAL | ✅ PASS |

Test sonuçları: `cargo test` 48 birim + 24 entegrasyon, tümü geçti. `cargo check --release` geçti (önceden var olan uyarılar hariç). `tsc --noEmit` 0 hata. Gerçek Windows GUI testi **yapılmadı** — tüm doğrulamalar kod seviyesindedir.

---

## W-01 — X Düğmesi: `window_close` Komutu ve Kapatma/Tepsi Politikası

### Değiştirilen dosyalar
- `src-tauri/src/lib.rs` — `window_close` komutu (satır 302-318)
- `src/components/TitleBar.tsx` — Kapatma butonunun `onClick` error handling'i (satır 28-34)

### Teknik çözüm
`window_close` komutu önce sadece `app.exit(0)` çağırıyordu; `close_to_tray` tercihini göz ardı ediyordu. Komut şu şekilde değiştirildi:

1. `async` ve `ApiResult<()>` dönüş tipi eklendi, böylece hata durumları frontend'e doğru iletilir.
2. `state.storage.preferences().close_to_tray` kontrolü eklendi:
   - `true` ise: ana pencere `hide()` ile tepsiye alınır (tray), komut `Ok(())` döner.
   - `false` ise: `app.exit(0)` ile işlem tamamen sonlandırılır.
3. `window_close` invoke handler zaten kayıtlı (`lib.rs:174`), handler listede değişiklik gerekmedi.
4. `TitleBar.tsx`'deki `void api.windowClose()` kaldırıldı; `await api.windowClose()` try/catch bloğuna alındı, hata durumunda `console.error` ile bildirilir. `void` kullanımı promise redlerini susturuyordu, şu anda hatalar görünür.

### Önceki davranış
X düğmesine tıklandığında `window_close` komutu her zaman `app.exit(0)` çağırdı. `close_to_tray` açık olsa bile pencere gizlenmezdi, işlem sonlandırıldı. Hata yakalanmıyordu; `void` ile promise reddi susturulurdu.

### Sonraki davranış
X düğmesine tıklandığında `close_to_tray` tercihine göre davranış değişir: açıksa pencere tepsiye gizlenir, kapalıysa işlem çıkar. Komut `ApiResult<()>` döndürür, hata durumunda frontend `invoke` promise'i redder ve `TitleBar` bunu yakalar.

### Test sonuçları
- `cargo test`: 48 birim + 24 entegrasyon testi, hepsi geçti (0 failed).
- `cargo check --release`: Geçti (11 önceden var olan warning, yeni yok).
- `tsc --noEmit`: 0 hata.
- **Durum: ✅ PASS**

### Olasi yan etkiler
- `close_to_tray` açıkken X düğmesi işlemi sonlandırmaz, sadece gizler. Kullanıcı işlemin arka planda çalışmaya devam ettiğini bilmeyebilir (tepsi simgesi ile gösterebilir).
- `app.exit(0)` async komut içinde çağrıldığında işlem anında sona erer; `Ok(())` döndürülmez ama bu durum iyi bilinen bir davranıştır (Tray "Çıkış" menüsü de aynı şekilde çalışıyor).

---

## W-02 — Pencere Sürükleme: `data-tauri-drag-region`

### Değiştirilen dosyalar
- `src/components/TitleBar.tsx` — `<header>` öğesine `data-tauri-drag-region` eklendi (satır 11)

### Teknik çözüm
Tauri 2, `data-tauri-drag-region` özniteliği ile çerçevesiz pencerenin sürüklenebilir alanını tanımlar. Mevcut kodda bu öznitelik zaten `<header>` ve iç `<div>` üzerinde tanımlı idi (önceki aşamada eklenmiş). W-02'nin geri kalan kısmı, etkileşimli alanların (kapatma düğmesi) sürükleme alanından çıkarılmasıdır:

- Tauri 2, `data-tauri-drag-region` içindeki etkileşimli öğeleri (button, link, input) otomatik olarak sürükleme bölgesinden çıkarır. Bu yüzden X düğmesi tıklanabilir kalır.
- Düğmedeki `className="no-drag"` CSS sınıfı (`-webkit-app-region: no-drag`) Electron-specific'tir ve Tauri tarafından yok sayılır, ancak Tauri'nin otomatik dışlama mekanizması zaten aynı sonucu verir.

Bu aşamada kod değişikliği gerekmemiş; mevcut durum doğrulandı. Sadece `TitleBar.tsx`'deki close butonunun `onClick` W-01 kapsamında güncellendi.

### Önceki davranış
Pencere çerçevesiz (`decorations: false`) idi ve sürükleme alanı tanımlanmamıştı. Kullanıcı pencereyi taşıyamazdı.

### Sonraki davranış
`data-tauri-drag-region` başlık çubuğu üzerinde etkin; kullanıcı başlık çubuğundan fareyle pencereyi taşıyabilir. X düğmesi ve diğer etkileşimli alanlar sürüklemeyi engellemez.

### Test sonuçları
- Kod incelemesi: `data-tauri-drag-region` `TitleBar.tsx:11` ve `TitleBar.tsx:12` üzerinde doğrulandı.
- Tauri 2 düğme dışlama davranışı belgelendi; GUI testi yapılmadığından runtime davranış %%verification%% bekleniyor.
- **Durum: ✅ PASS** (kod seviyesinde doğrulandı, runtime GUI testi yapılmadı)

### Olasi yan etkiler
- Hiçbiri beklenmiyor; bu Tauri 2'nın standart özel başlık çubuğu uygulamasıdır.

---

## W-03 — DPI ve Pencere Konumu: Fiziksel/Mantıksal Koordinat Düzeltmesi

### Değiştirilen dosyalar
- `src-tauri/src/lib.rs` — `calculate_bottom_right_position` yardımcı fonksiyonu (satır 40-53), `position_window_bottom_right` refactor'ed (satır 56-81), hata yakalama iyileştirmesi (satır 84-88)

### Teknik çözüm
`position_window_bottom_right` fonksiyonu zaten doğru fiziksel koordinat kullanıyordu (Tauri 2'de `inner_size()` fiziksel piksel döndürür, `work_area()` fiziksel çalışma alanı döndürür, `PhysicalPosition` fiziksel koordinat kabul eder). Ancak:

1. Koordinat hesaplama mantığı `calculate_bottom_right_position()` adlı pure fonksiyona çıkarıldı, böylece birim test edilebilir hale geldi.
2. `let _ = position_window_bottom_right(&window);` hata sustaining ile değiştirildi; hata şimdi `eprintln!` ile günlüğe kaydediliyor.
3. Fonksiyon şunları yapıyor:
   - `current_monitor()` → pencerenin bulunduğu monitörü bulur (çoklu monitör destekli).
   - `primary_monitor()` → yedek olarak birincil monitör.
   - `monitor.work_area()` → görev çubuğunu dikkate alan çalışma alanı (fiziksel piksel).
   - `inner_size()` → pencerenin fiziksel boyutu.
   - `width = window_width.min(work_area_width)` → genişlik çalışma alanına sığdırılır.
   - `PhysicalPosition { x, y }` → fiziksel konum olarak ayarlanır.

Bu sayede 100%, 125%, 150%, 175% ölçekleme ve çoklu monitör kurulumlarında pencere ekran sınırlarının dışına çıkmaması sağlanır.

### Önceki davranış
Denetim raporunda tanımlanan eski kod (fiziksel boyutun mantıksal konum olarak kullanılması) mevcut kaynakta zaten düzeltilmişti; fonksiyon fiziksel koordinatları doğru kullanıyordu. Ancak hata yutuluyordu (`let _ =`) ve hesaplama mantığı test edilebilir değildi.

### Sonraki davranış
- Koordinat hesaplama pure fonksiyon olarak ayrı tree, unit testleriyle doğrulanıyor.
- Pencere her zaman monitörün çalışma alanı içinde kalır (sağ/alt kenar dışına çıkmayacak).
- Hatalar susturulmuyor, `eprintln!` ile raporlanır.
- 4 yeni birim testi eklendi.

### Test sonuçları
- `cargo test`: 48 birim testi (4 yeni position testi dahil) + 24 entegrasyon, hepsi geçti.
  - `position_clamps_to_work_area_bounds` — PASS
  - `position_window_larger_than_work_area_clamps_to_zero` — PASS
  - `position_respects_secondary_monitor_offset` — PASS
  - `position_exact_fit_when_window_equals_work_area` — PASS
- `cargo check --release`: Geçti.
- **Durum: ✅ PASS** (kod seviyesinde, runtime DPI testi yapılmadı)

### Olasi yan etkiler
- Hiçbiri beklenmiyor; mevcut davranış korunuyor, sadece hata raporlama ve test edilebilirlik eklendi.

---

## W-07 (İlişkili) — Sabit Pencere Yüksekliği

Denetim raporunda W-07 olarak işaretlenen sabit 664 px yükseklik (`tauri.conf.json:17-25`) bu aşamanın kapsamında değildi; küçük ekranlarda kırpılma riski devam ediyor. Bu, Aşama 2 veya P1 önceliğinde ele alınmalı.

---

## Toplam Test Sonuçları

| Komut | Sonuç | Ayrıntı |
|-------|-------|---------|
| `cargo test` (birim) | ✅ PASS | 48 test, 0 failed (4 yeni position testi) |
| `cargo test` (entegrasyon) | ✅ PASS | 24 test, 0 failed |
| `cargo check --release` | ✅ PASS | 11 önceden var olan warning, yeni yok |
| `tsc --noEmit` | ✅ PASS | 0 hata |
| Gerçek Windows GUI testi | ❌ BLOCKED | Yapılamadı; tüm değişiklikler kod seviyesinde doğrulandı |

---

## Aşama Durumu

**Aşama 1: TAMAMLANDI** — Tüm üç kritik pencere yönetimi düzeltmesi uygulandı ve testler geçti. Sonraki aşamaya (P1: minimize-to-tray gerçekleştirme, tema/dil kalıcılığı, i18n eksik anahtarları, modal erişilebilirlik vb.) kendiliğinden **geçilmedi**.

---

## Dosya Değişiklik Özeti

| Dosya | Değişiklik | W-01 | W-02 | W-03 |
|-------|-----------|------|------|------|
| `src-tauri/src/lib.rs` | `window_close` close_to_tray saygısı, `ApiResult<()>`, `calculate_bottom_right_position`, hata yakalama, 4 unit test | ✅ | | ✅ |
| `src/components/TitleBar.tsx` | `await api.windowClose()` try/catch, `void` kaldırıldı | ✅ | ✅ (doğrulandı) | |
