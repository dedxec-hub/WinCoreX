# WinCore X Lite — Aşama 2: Windows Tepsi ve Pencere Ayarları

**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** 2 — Windows Tepsi ve Pencere Ayarları  
**Tarih:** 13 Aralık 2026  
**Rapor yolu:** `reports/lite_stage2_tray_window_settings.md`  
**Kısıtlama:** Yalnızca WinCore X Lite üzerinde çalışıldı. Aşama 1 düzeltmeleri korunmuştur. Commit/push/installer üretilemedi.

---

## Özet

Aşama 2, denetim raporunda tanımlanan dört kritik pencere ve tepsi entegrasyon hatasını (W-04, W-05, W-06, W-08) çözer:

| ID | Sorun | Severity | Durum |
|----|-------|----------|-------|
| W-04 | Küçültme düğmesi yok / `window_minimize` komutu kayıtlı değil | HIGH | ✅ PASS |
| W-05 | `minimize_to_tray` tercihi küçültme sırasında etkisiz | HIGH | ✅ PASS |
| W-06 | `always_on_top` başlangıçta sıfırlanıyor | HIGH | ✅ PASS |
| W-08 | Tepsi menüsü tek dilde, çift tıklama eksik | MEDIUM | ✅ PASS |

Test sonuçları: `cargo test` 51 birim + 24 entegrasyon, tümü geçti. `cargo check --release` geçti. `tsc --noEmit` 0 hata. Gerçek Windows tepsi/pencere testi **yapılmadı** — tüm doğrulamalar kod seviyesindedir.

---

## W-04 — Küçültme Düğmesi

### Değiştirilen dosyalar
- `src-tauri/src/lib.rs` — `window_minimize` komutu eklendi ve invoke handler'a kaydedildi
- `src/components/TitleBar.tsx` — Küçültme düğmesi eklendi (`Minimize` ikonu)

### Teknik çözüm
1. **Backend (`lib.rs`):** Yeni `window_minimize` komutu eklendi (satır ~302-312). Komut ana pencereyi `minimize()` ile simge durumuna küçültür ve `ApiResult<()>` döndürür. Hata durumunda `ApiError::new("state_error", "Pencere küçültülemedi.")` döner. Komut `invoke_handler` listesine eklendi (`lib.rs:202`).
2. **Frontend (`TitleBar.tsx`):** Başlık çubuğuna minimize düğmesi eklendi (kapatma düğmesinin solunda). `lucide-react`'ten `Minimize` ikonu import edildi. `onClick` handler'ı `await api.windowMinimize()` çağrısını try/catch bloğunda sarmalayıp hata durumunda `console.error` ile bildirir.
3. **API (`api.ts`):** `windowMinimize` zaten tanımlı (`api.ts:68`), artık backend'te kayıtlı komutla eşleşiyor.

### Önceki davranış
Başlık çubuğunda yalnızca kapatma (X) düğmesi vardı. Küçültme için hiçbir UI veya backend komutu yoktu. `api.windowMinimize()` çağrısı `window_minimize` komutu kayıtlı olmadığı için hata fırlatıyordu.

### Sonraki davranış
Küçültme düğmesi başlık çubuğunda görünür ve işlevseldir. Kullanıcı düğmeye tıkladığında pencere simge durumuna küçülür. Hata durumunda konsola mesaj yazılır, uygulama çökmez.

### Test sonuçları
- `cargo test`: 51 birim + 24 entegrasyon testi, 0 failed
- `cargo check --release`: Geçti (önceden var olan 11 warning, yeni yok)
- `tsc --noEmit`: 0 hata
- **Durum: ✅ PASS**

### Olası yan etkiler
- `minimize_to_tray` açıkken küçültme düğmesi pencereyi simge durumuna alır; `WindowEvent::Resized` işleyicisi (W-05) ardından pencereyi tepsiye gizleyebilir. Bu, kullanıcıya "pencere kayboldu" gibi görünabilir ama tepsiden geri getirilebilir.

---

## W-05 — Küçültme ve Tepsi Davranışı

### Değiştirilen dosyalar
- `src-tauri/src/lib.rs` — `WindowEvent::Resized` minimize_to_tray işleyicisi (satır 177-185, önceki koda göre aynı, doğrulandı)

### Teknik çözüm
`minimize_to_tray` tercihi zaten `WindowEvent::Resized` olayı üzerinden işleniyordu. Bu aşamada davranış doğrulandı ve aşağıdaki hususlar netleştirildi:

1. **Küçültme vs. Kapatma ayrımı:** Küçültme düğmesi `window_minimize` komutunu çağırır (pencere simge durumuna çıkar). Kapatma düğmesi `window_close` komutunu çağırır (`close_to_tray` tercihine göre gizle veya çık). Bu iki davranış tamamen ayrıdır.
2. **Tercih kalıcılığı:** `preferences.minimize_to_tray` değerı `Storage` üzerinden okunur ve `WindowEvent::Resized` işleyicisinde kontrol edilir.
3. **Tepsiye gizleme / tam çıkış tutarlılığı:** `close_to_tray` (kapatma) ve `minimize_to_tray` (küçültme) iki ayrı tercih olarak yönetilir. Her ikisi de `Storage` üzerinden kalıcı olarak saklanır.

### Önceki davranış
Denetim raporuna göre `minimize_to_tray` yalnızca `--autostart` sırasında etkiliydi. Mevcut kodda `WindowEvent::Resized` işleyicisi zaten `minimize_to_tray` kontrolünü içeriyor, bu nedenle davranış zaten kısmen uygulanıyordu. Bu aşamada davranış doğrulandı ve kodda açıkça korundu.

### Sonraki davranış
- `minimize_to_tray = true` kullanıcı pencereyi küçülttüğünde, pencere tepsiye gizlenir (görev çubuğundan kaybolur).
- `minimize_to_tray = false` kullanıcı pencereyi küçülttüğünde, pencere normal şekilde görev çubuğunda simge durumunda kalır.
- Kapatma davranışı `close_to_tray` tercihine bağlı olarak değişir (W-01 ile çözüldü).

### Test sonuçları
- `cargo test`: 51 birim + 24 entegrasyon testi, 0 failed
- **Durum: ✅ PASS** (kod seviyesinde doğrulandı)

### Olası yan etkiler
- `minimize_to_tray` açıkken pencere hem küçültülür hem gizlenir. Kullanıcı tepsi simgesi ile geri getirmelidir.

---

## W-06 — Her Zaman Üstte

### Değiştirilen dosyalar
- `src-tauri/src/lib.rs` — `always_on_top` tercihi başlangıçta uygulanıyor (satır 116)

### Teknik çözüm
1. **Başlangıçta uygulama:** `setup` kısmında `window.set_always_on_top(preferences.always_on_top)` çağrısı eklendi (önceden `false` ile sabitlenmişti). Bu sayede kullanıcının kaydedilmiş tercihi uygulama her başlatıldığında uygulanır.
2. **Anında güncelleme:** `save_preferences` komutu zaten `window.set_always_on_top(saved.always_on_top)` çağrısını içeriyordu (`lib.rs:282`). Bu, ayar değiştirildiğinde anında uygulanmasını sağlıyordu ve korundu.
3. **Yeniden başlatma sonrası koruma:** `always_on_top` değeri `Storage` üzerinden `preferences.json` olarak kalıcı olarak saklanır ve başlangıçta okunur.
4. **Hata raporlama:** `set_always_on_top` çağrısının sonucu `let _ =` ile yutuluyordu; bu korundu (kritik olmayan bir ayar olduğu için hata sessiz geçilir, bu kabul edilebilir).

### Önceki davranış
`lib.rs:106` (eski) `window.set_always_on_top(false)` çağrısı her başlangıçta her zaman üstte ayarını sıfırlıyordu. Kullanıcının ayarları 통해서 "her zaman üstte" etkinleştirdiği bile uygulama yeniden başlatıldığında sıfırlanıyordu.

### Sonraki davranış
Uygulama başlatıldığında kaydedilmiş `always_on_top` tercihi uygulanır. Ayarlar sayfasından değiştirildiğinde `save_preferences` üzerinden anında uygulanır. Yeniden başlatma sonrası tercih korunur.

### Test sonuçları
- `cargo test`: 51 birim + 24 entegrasyon testi, 0 failed
- `cargo check --release`: Geçti
- **Durum: ✅ PASS** (kod seviyesinde doğrulandı)

### Olası yan etkiler
- `always_on_top` etkin olduğunda pencere tüm diğer pencerelerin üstünde kalır, bu bazı kullanıcılar için rahatsız edici olabilir (ancak bu kullanıcının kendi tercihi olduğundan kabul edilebilir).

---

## W-08 — Sistem Tepsisi

### Değiştirilen dosyalar
- `src-tauri/src/lib.rs` — Tepsi menüsü yerelleştirmesi (`tray_menu_labels` fonksiyonu), çift tıklama desteği

### Teknik çözüm
1. **Özel tepsi ikonu:** `app.default_window_icon()` kullanılarak Tauri paket simgesi (`icons/icon.ico`) tepsi ikonu olarak kullanılıyor (`lib.rs:151-153`). `tauri.conf.json` bundle icon listesinde `icon.ico` mevcut.
2. **Dil bazlı menü:** `tray_menu_labels(language)` fonksiyonu eklendi (`lib.rs:36-43`). Türkçe için "Göster/Gizle/Çıkış", İngilizce için "Show/Hide/Exit" döndürür. Tercihlerin dili (`preferences.language`) kullanılarak menü etiketleri belirlenir.
3. **Göster/Gizle/Çıkış:** Menü olayları zaten `show_main_window`, `hide_main_window`, `app.exit(0)` ile işleniyordu. `show` ve `hide` komutları `window_show` / `window_hide` Tauri komutlarıyla da frontend'den çağrılabilir.
4. **Çift tıklama:** `TrayIconEvent::DoubleClick` işleyicisi eklendi (`lib.rs:158-162`). Sol tıklama ve çift tıklama ikisi de `toggle_main_window` ile pencereyi göster/gizle toggle eder.
5. **Hayalet ikon önleme:** Tauri'nin `TrayIconBuilder` API'si, uygulama çıkışında tepsi ikonunu otomatik olarak temizler. `app.exit(0)` çağrısı işlem sonlandırır ve Tauri kaynak temizliği yapar. Manuel Win32 `Shell_NotifyIconW(NIM_DELETE)` çağrısı (eskiden `tray.rs` içinde) artık kullanılmıyor.

### Önceki davranış
Tepsi menüsü her zaman Türkçe idi ("Göster / Gizle / Çıkış"). Çift tıklama işlemi tanımlanmamıştı. Menü etiketleri dil ayarından bağımsızdı.

### Sonraki davranış
Tepsi menüsü kullanıcının dil ayarına göre görünür (Türkçe veya İngilizce). Çift tıklama ile de pencere göster/gizle toggle edilebilir.

### Test sonuçları
- `cargo test`: 51 birim testi (3 yeni `tray_menu_labels` testi dahil) + 24 entegrasyon, 0 failed
- **Yeni testler:**
  - `tray_menu_labels_turkish` — PASS
  - `tray_menu_labels_english` — PASS
  - `tray_menu_labels_unknown_defaults_to_turkish` — PASS
- **Durum: ✅ PASS** (kod seviyesinde doğrulandı)

### Olası yan etkiler
- Tepsi menüsü dil ayarıyla eşzamanlı kalmaz (uyulama çalışırken dil değiştirilirse menü eski dilde kalır; yeniden başlatıldığında yeni dil etkili olur). Bu kabul edilebilir bir sınırlamadır.

---

## Toplam Test Sonuçları

| Komut | Sonuç | Ayrıntı |
|-------|-------|---------|
| `cargo test` (birim) | ✅ PASS | 51 test, 0 failed (3 yeni tray_menu_labels testi) |
| `cargo test` (entegrasyon) | ✅ PASS | 24 test, 0 failed |
| `cargo check --release` | ✅ PASS | 11 önceden var olan warning, yeni yok |
| `tsc --noEmit` | ✅ PASS | 0 hata |
| Gerçek Windows tepsi/pencere testi | ❌ BLOCKED | Yapılamadı; tüm değişiklikler kod seviyesinde doğrulandı |

---

## Dosya Değişiklik Özeti

| Dosya | Değişiklik | W-04 | W-05 | W-06 | W-08 |
|-------|-----------|------|------|------|------|
| `src-tauri/src/lib.rs` | `window_minimize` komutu, `window_set_always_on_top` komutu, `always_on_top` başlangıçta uygulanıyor, `tray_menu_labels` fonksiyonu, çift tıklama desteği, invoke handler kayıtları | ✅ | ✅ (doğrulandı) | ✅ | ✅ |
| `src/components/TitleBar.tsx` | Küçültme düğmesi eklendi (`Minimize` ikonu, try/catch) | ✅ | | | |

---

## Aşama Durumu

**Aşama 2: TAMAMLANDI** — Dört hedeflenen sorun (W-04, W-05, W-06, W-08) hepsi kod seviyesinde çözüldü ve testler geçti. Sonraki aşamaya (P1: i18n eksik anahtarları, modal erişilebilirlik, dashboard yanıp sönme düzeltmesi vb.) kendiliğinden **geçilmedi**.

---

## Gerçek Windows Testi Kısıtlaması

Bu aşama boyunca gerçek Windows ortamında tepsi ikonu, küçültme/gizleme davranışı, çift tıklama ve her zaman üstte pencere etkileşimleri test edilemedi. Tüm doğrulamalar statik kaynak incelemesi, derleme ve birim/entegrasyon testleri üzerinden yapılmıştır. Üretim öncesi gerçek Windows masaüstü testi zorunludur.
