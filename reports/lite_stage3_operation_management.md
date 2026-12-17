# WinCore X Lite — Aşama 3: İşlem Yönetimi ve Eşzamanlılık Düzeltmeleri

**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** 3 — İşlem Yönetimi ve Eşzamanlılık Düzeltmeleri  
**Tarih:** 13 Aralık 2026  
**Rapor yolu:** `reports/lite_stage3_operation_management.md`  
**Kısıtlama:** Yalnızca WinCore X Lite üzerinde çalışıldı. Aşama 1 ve 2 düzeltmeleri korunmuştur. Commit/push/installer üretilemedi.

---

## Özet

Aşama 3, denetim raporunda tanımlanan üç kritik işlem yönetimi ve eşzamanlılık hatasını çözer:

| ID | Sorun | Severity | Durum |
|----|-------|----------|-------|
| W-09 | Global işlem kilidi işlemleri gereksiz yere serileştiriyor | HIGH | ✅ PASS |
| — | İşlem durumu API'si eksik | MEDIUM | ✅ PASS |
| W-10 | PowerShell `run_and_wait` stderr yakalanamıyor | MEDIUM | ✅ PASS |

Test sonuçları: `cargo test` 61 birim + 24 entegrasyon, tümü geçti. `cargo check --release` geçti. `tsc --noEmit` 0 hata.

---

## W-09 — Global İşlem Kilidi: Kaynak-Anahtarlı Koordinatör

### Değiştirilen dosyalar
- `src-tauri/src/operation.rs` (yeni dosya) — `OperationManager`, `OperationGuard`, `OperationKind`, `OperationStatus`, `OperationSnapshot`
- `src-tauri/src/lib.rs` — `AppState` yapısı, tüm `begin()` çağrıları, `get_operations` komutu

### Teknik çözüm
Mevcut tek global `operation: Mutex<()>` kilidi kaldırıldı. Yerine `OperationManager` eklendi, her işlem türü için bağımsız `AtomicBool` bayrak kilidi kullanıyor:

| İşlem Türü | Kilit | Kullanıldığı Komut |
|------------|-------|-------------------|
| `MemoryTrim` | `memory_trim` | `clean_memory` |
| `CleanupFilesystem` | `cleanup_filesystem` | `run_cleanup` |
| `StartupRegistry` | `startup_registry` | `set_startup_entry_enabled` |
| `Preferences` | `preferences` | `save_preferences` |
| `CleanupRollback` | `cleanup_rollback` | (gelecek kullanım için) |

### Önceki davranış
`AppState.operation: Mutex<()>` tek kilidi tüm işlemler tarafından paylaşıyordu. `clean_memory` (RAM temizliği) 900 saniye boyunca kilidi tuttuğu sırada `set_startup_entry_enabled` (kayıt defteri yazma) ve `save_preferences` (tercih kaydı) gibi bağımsız işlemler de `busy` hatası alıyordu.

### Sonraki davranış
Her işlem türü kendi `AtomicBool` bayrağını kullanır. RAM temizliği ve dosya temizliği eşzamanlı çalışabilir. Kayıt defteri ve tercih işlemleri dosya işlemlerinden bağımsızdır. Sadece aynı kaynağı kullanan işlemler serileştirilir.

### Test sonuçları
- `cargo test`: 61 birim + 24 entegrasyon testi, 0 failed
- Yeni testler: `independent_operations_run_concurrently`, `same_resource_operations_conflict`, `different_operations_do_not_conflict`, `guard_drop_releases_lock`, `mark_completed_records_status`, `mark_failed_records_error`, `get_operations_limited_to_50`
- **Durum: ✅ PASS**

### Olası yan etkiler
- İki işlem aynı anda farklı kaynakları kilitlemeye çalışırsa herhangi bir deadlock yok (tek kilit alınıyor).
- Bir işlem hata verirse kilit `Drop` aracılığıyla serbest bırakılır.

---

## İşlem Durumu API'si

### Değiştirilen dosyalar
- `src-tauri/src/operation.rs` — `OperationSnapshot`, `OperationManager::get_operations`
- `src-tauri/src/lib.rs` — `get_operations` Tauri komutu
- `src/lib/types.ts` — `OperationSnapshot`, `OperationKind`, `OperationStatus` türleri
- `src/lib/api.ts` — `api.getOperations()` wrapper

### Teknik çözüm
1. `OperationSnapshot` yapısı: `id`, `kind`, `status`, `started_at`, `finished_at`, `error_message`
2. `get_operations` Tauri komutu: son 50 işlemi döndürür
3. Frontend `api.getOperations()`: `invoke<OperationSnapshot[]>("get_operations")`
4. Her işlem `begin()` çağrıldığında `Running` olarak kaydedilir; `mark_completed()` veya `mark_failed()` ile sonlandırılır
5. Hata durumunda `error_message` alanıyla hata iletisi frontend'e aktarılır
6. İptal edilemeyen işlemler (örn. `clean_memory` zaten başladığında) `mark_failed` ile rõ bir hata mesajı döner; "iptal edilebilir gibi gösterilmez"

### Önceki davranış
İşlem durumu yoktu. Frontend bir komutu çağırdığında sadece sonuç veya hata dönüyordu; başlangıç, devam, tamamlanma, başarısızlık durumları ayrı ayrı bildirilmiyordu.

### Sonraki davranış
Frontend `get_operations()` ile tüm işlemlerin durumunu görebilir. Her işlem `Running`, `Completed`, veya `Failed` durumu ile birlikte başlangıç/bitiş zamanı ve hata mesajını içerir.

### Test sonuçları
- `cargo test`: 61 birim + 24 entegrasyon testi, 0 failed
- **Durum: ✅ PASS**

### Olası yan etkiler
- İşlem geçmişi sonsuz olarak büyümez; son 50 işlem tutulur.

---

## W-10 — PowerShell `run_and_wait` Stdout/Stderr Hatası

### Değiştirilen dosyalar
- `src-tauri/src/powershell.rs` — `run_and_wait` fonksiyonu (satır 308-311)

### Teknik çözüm
`run_and_wait` fonksiyonunda `stderr` akışı `child.stdout.take()` ile okunuyordu; doğru `child.stderr.take()` ile okunmalıydı. Bu sayede stderr her zaman boş geliyordu ve `diagnose_error` gerçek hata çıkışını göremiyordu.

```rust
// Önceki (hatalı):
let stderr = child.stdout.take().map(read_pipe)...;

// Sonraki (düzeltilmiş):
let stderr = child.stderr.take().map(read_pipe)...
```

### Büyük çıktı deadlock önleme
`stdout` ve `stderr` ayrı thread'lerde `read_pipe` ile okunur, böylece bir akış dolduğunda diğerinin okunması engellenmez.

### Önceki davranış
PowerShell komutunda hata oluştuğunda `stderr` her zaman boş geldi. `diagnose_error("command_failed", &stderr, &stdout)` gerçek stderr'i göremedi, bu nedenle kullanıcıya "Sistem komutu başarısız oldu" gibi genel bir hata mesajı gösterildi. Yönetici izni hatası, Defender engeli gibi spesifik durumlar doğru tespit edilemiyordu.

### Sonraki davranış
`stderr` doğru okunur. `diagnose_error` gerçek stderr içeriğine dayalı olarak "yönetici izni gerekiyor", "Defender engelledi", "işlem iptal edildi" gibi spesifik mesajlar döndürebilir.

### Test sonuçları
- `cargo test`: 61 birim + 24 entegrasyon testi, 0 failed
- Yeni testler: `run_and_wait_captures_stdout`, `run_and_wait_captures_stderr`, `run_and_wait_captures_both_streams`
- **Durum: ✅ PASS**

### Olası yan etkiler
- Hiçbiri beklenmiyor; bu basit bir bug fixidir.

---

## Toplam Test Sonuçları

| Komut | Sonuç | Ayrıntı |
|-------|-------|---------|
| `cargo test` (birim) | ✅ PASS | 61 test, 0 failed (7 yeni test: 4 operation + 3 powershell) |
| `cargo test` (entegrasyon) | ✅ PASS | 24 test, 0 failed |
| `cargo check --release` | ✅ PASS | 11 önceden var olan warning, yeni yok |
| `tsc --noEmit` | ✅ PASS | 0 hata |
| Gerçek Windows GUI testi | ❌ BLOCKED | Yapılamadı; tüm değişiklikler kod seviyesinde doğrulandı |

---

## Dosya Değişiklik Özeti

| Dosya | Değişiklik | W-09 | İşlem API | W-10 |
|-------|-----------|------|-----------|------|
| `src-tauri/src/operation.rs` | Yeni dosya: OperationManager, OperationGuard, tipler, 7 test | ✅ | ✅ | |
| `src-tauri/src/lib.rs` | `AppState.operations`, `begin(kind)`, `get_operations` komutu, tüm begin çağrıları güncellendi | ✅ | ✅ | |
| `src-tauri/src/powershell.rs` | `run_and_wait` stderr düzeltmesi, 3 yeni test | | | ✅ |
| `src/lib/types.ts` | `OperationSnapshot`, `OperationKind`, `OperationStatus` türleri | | ✅ | |
| `src/lib/api.ts` | `api.getOperations()` wrapper | | ✅ | |

---

## Aşama Durumu

**Aşama 3: TAMAMLANDI** — Üç hedeflenen sorun (W-09, İşlem Durumu API'si, W-10) hepsi kod seviyesinde çözüldü ve testler geçti. Sonraki aşamaya (P1: i18n eksik anahtarları, modal erişilebilirlik, dashboard yanıp sönme düzeltmesi vb.) kendiliğinden **geçilmedi**.

---

## Gerçek Windows Testi Kısıtlaması

Bu aşama boyunca gerçek Windows ortamında işlem eşzamanlılığı, PowerShell stderr yakalama ve işlem durumu API'si test edilemedi. Tüm doğrulamalar statik kaynak incelemesi, derleme ve birim/entegrasyon testleri üzerinden yapılmıştır. Üretim öncesi gerçek Windows masaüstü testi zorunludur.
