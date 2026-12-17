# WinCore X Lite — Aşama 4: GoodbyeDPI ve Zapret2 Gerçek Motor Entegrasyonu Analizi

**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** 4 — DPI Motor Entegrasyonu Analizi ve Planı  
**Tarih:** 13 Aralık 2026  
**Rapor yolu:** `reports/lite_stage4_dpi_engine_integration_plan.md`  
**Kısıtlama:** Yalnızca analiz yapılır. Kod değiştirilmez. Sürücü veya servis yüklenmez. İnternetten dosya indirilmez. Mevcut motor dosyaları değiştirilmez. Test silinmez veya atlanmaz. BAT/CMD kullanılmaz. WinCore X ana projesine dokunulmaz. Commit, push veya Release yapılmaz.

---

## 1. Mevcut Entegrasyon Durumu

### 1.1 DPI Modülü Mimarisi (`src-tauri/dpi-module/`)

DPI modülü, iskelet seviyesinde tanımlanmış ve kısmen implementasyonu yapılan bir yapıdadır. Modül yapısı:

| Dosya | İçerik | Durum |
|-------|--------|-------|
| `lib.rs` | Modül dışa aktarımları, `DpiMotor` trait kullanıcıları | ✅ Tamam (iskelet) |
| `dpi.rs` | `MotorTipi`, `MotorDurumu`, `SurucuDurumu`, `MotorHata`, `SurucuHata`, `DpiMotor` trait | ✅ Tamam (tipler ve trait) |
| `config.rs` | `DpiConfig`, varsayılan yollar ve parametreler | ✅ Tamam (sabitler) |
| `validator.rs` | Executable, parametre, drive, motor doğrulama | ✅ Tamam (sadece varlık kontrolü) |
| `process.rs` | Süreç başlatma/durdurma/durum kontrolü | ✅ Tamam (temel işlem) |
| `logger.rs` | Bellek içi günlük (max 1000 giriş) | ✅ Tamam (bellek içi) |
| `zapret2.rs` | `Zapret2Motor` implementasyonu | ⚠️ Kısmi (hatalı başarı sinyali) |

### 1.2 Motor Tipleri

`MotorTipi` enum'ında iki değer tanımlanmıştır:

| Tip | Durum | Implementasyon |
|-----|-------|---------------|
| `Zapret2` | Var | `Zapret2Motor` (`zapret2.rs`) |
| `GoodbyeDPI` | Sadece enum değer | **Yok** — hiçbir implementasyon yok |

### 1.3 Tauri Komut Bağlantısı (`src-tauri/src/lib.rs`)

DPI ile ilgili dört Tauri komutu kayıtlıdır:

| Komut | Tanım | Durum |
|-------|-------|-------|
| `get_dpi_motor_status` | `lib.rs:429-433` | ✅ Kayıtlı, `state.dpi_motor.durum()` çağırır |
| `dpi_motor_baslat` | `lib.rs:437-457` | ⚠️ Kayıtlı, sadece `Zapret2` kabul eder |
| `dpi_motor_durdur` | `lib.rs:460-471` | ⚠️ Kayıtlı, sadece `Zapret2` kabul eder |
| `dpi_parametreler` | `lib.rs:474-482` | ✅ Kayıtlı, `Zapret2Motor` yeni örneği üzerinden |

**Kritik kısıtlama:** `dpi_motor_baslat` ve `dpi_motor_durdur` komutları `MotorTipi::GoodbyeDPI` gelirse `ApiError::unsupported("Desteklenmeyen motor tipi")` döner. GoodbyeDPI için hiçbir komut akışı yoktur.

### 1.4 Frontend Bağlantısı (`src/`)

Frontend'de **hiçbir DPI-related dosya yoktur**. Grep sonucu `src/` dizininde `goodbye`, `GoodbyeDPI`, `zapret`, `Zapret`, `dpi`, `DPI` geçen hiçbir `.ts`/`.tsx` dosyası bulunamadı. `api.ts` içinde DPI wrapper'ı yoktur. Hiçbir React sayfası DPI motorunu başlatamaz, durduramaz veya durumunu göremez.

### 1.5 Tauri Bundle Kaynakları (`tauri.conf.json`)

```json
"resources": {}
```

Bundle kaynak alanı **boştur**. Hiçbir DPI runtime dosyası (winws2.exe, goodbyedpi.exe, WinDivert.dll, WinDivert32/64.sys, Lua dosyaları) paketleme listesinde yoktur. Uygulama kurulduğunda bu dosyaların hiçbiri masaüstüne gelmez.

### 1.6 Önceki Aşama Raporlarıyla Tutarlılık

- `wincorex_lite_stage6_zapret2.md`: **BLOCKED** — çalıştırılabilir/WinDivert dosyaları yok, başlatma profili eksik, gerçek sürücü testi yapılmadı.
- `wincorex_lite_stage7_goodbyedpi.md`: İskelet seviyesinde, motor yok, tamamlanmadı.
- Bu rapor, her iki aşama raporunun bulgularını kod seviyesinde doğrular ve genişletir.

---

## 2. Eksik Motor ve Bağımlılıklar

### 2.1 Zapret2 Eksikleri

| Bileşen | Beklenen | Mevcut | Durum |
|---------|----------|--------|-------|
| Ana executable | `zapret.exe` (upstream build ürünü) | Sadece config sabiti (`config.rs:10`) | ❌ Dosya yok |
| WinDivert DLL | `WinDivert.dll` (x64/x86) | Yok | ❌ Dosya yok |
| WinDivert Driver | `WinDivert64.sys` / `WinDivert32.sys` | Yok | ❌ Dosya yok |
| Lua dosyaları | `zapret-lib.lua`, `lua/in.lua`, `lua/out.lua` | Yolu sabitlenmiş ama dosya yok | ❌ Dosya yok |
| Sürücü klasörü | `C:\Program Files\WinCore X\xecdi` | Yolu sabitlenmiş ama klasör yok | ❌ Klasör yok |
| Çalışma dizini | Mutlak, uygulama resource dir | Göreli, CWD-dependent (`process.rs:16-27`) | ⚠️ Riskli |
| Başlatma parametreleri | Gerçek CLI profili | `-status` (durum sorgusu, motor başlatma değil) | ❌ Yanlış |
| Başarı sinyali | WinDivert/SCM driver durumu | 500 ms process alive = "driver loaded" | ❌ False positive |
| Durdurma | Kontrollü process handle + driver cleanup | `taskkill /PID /F /T` (zorla) | ⚠️ Zorla sonlandırma |

### 2.2 GoodbyeDPI Eksikleri

| Bileşen | Beklenen | Mevcut | Durum |
|---------|----------|--------|-------|
| Motor sınıfı | `GoodbyeDPIMotor` (`DpiMotor` trait impl) | Yok | ❌ Hiç yok |
| Ana executable | `goodbyedpi.exe` (upstream release) | Sadece config sabiti | ❌ Dosya yok |
| WinDivert DLL | `WinDivert.dll` | Yok | ❌ Dosya yok |
| WinDivert Driver | `WinDivert64.sys` / `WinDivert32.sys` | Yok | ❌ Dosya yok |
| Kurulum klasörü | `C:\Program Files\GoodbyeDPI` | Sadece config sabiti | ❌ Klasör yok |
| Başlatma parametreleri | `--minimize`, `--no-pause` (whitelist'te var) | Sabitler var ama motor yok | ⚠️ Kullanılmıyor |
| Tauri komutu | `dpi_motor_baslat(GoodbyeDPI, ...)` | Reddedilir (`unsupported`) | ❌ Engelli |
| Frontend API | `api.goodbyedpiStart/Stop/Status` | Yok | ❌ Yok |
| Frontend UI | GoodbyeDPI sayfa/bileşen | Yok | ❌ Yok |

### 2.3 Ortak Eksikler

- **Resource bundling:** `tauri.conf.json` `"resources": {}` — hiçbir ikili dosya paketlenmiyor.
- **SHA-256 / imza doğrulama:** `validator.rs` sadece `Path::exists()` yapar. Hash, imza, publisher, sürüm doğrulaması yok.
- **UAC akışı:** `dpi_motor_baslat` `admin_gerekli` boolean'ı çağırandan alır; backend gerekliliği türetilmez. UAC kabul/red ayrımı yok (`powershell.rs`'teki `uac_cancelled` kalıbı DPI'de kullanılmıyor).
- **WinDivert SCM durumu:** Sürücünün yüklü yüklü olmadığı SCM (Service Control Manager) üzerinden sorgulanmıyor.
- **Motor süreç sahipliği:** `process.rs`'te `baslat_surec` sadece PID döner; child handle saklanmaz. `durdur_surec` `taskkill` ile zorla sonlandırır.

---

## 3. GoodbyeDPI Entegrasyon Planı

GoodbyeDPI, ValdikSS tarafından geliştirilen, WinDivert tabanlı bir DPI engelleme aracıdır. Resmi deposu: `https://github.com/ValdikSS/GoodbyeDPI`.

### 3.1 Gerekli Ön Koşullar (Analiz Seviyesinde)

1. **Upstream sürüm sabitleme:** Resmi GoodbyeDPI releaseından belirli bir sürüm seçilmeli (örn. `0.2.x` veya güncel stabil).
2. **Mimari belirleme:** x64 ve/veya x86 hedeflenmeli; ARM64 support henüz不明.
3. **WinDivert sürümü:** GoodbyeDPI'nin bağlı olduğu WinDivert sürümü belirlenmeli; diğer uygulamalarla çakışma riski değerlendirilmeli.
4. **Lisans:** GoodbyeDPI'nin lisansı (GPL-3.0 veya benzeri) incelenmeli; proprietary bir ürünle birlikte dağıtılabilirliği değerlendirilmeli.
5. **Çalışma dizini:** Mutlak resource path üzerinden çalıştırılmalı; göreli path kullanılmamalı.
6. **CLI profili:** `--minimize`, `--no-pause` gibi parametrelerin doğrulanmış bir profili oluşturulmalı.

### 3.2 Kod Seviyesinde Gerekli Değişiklikler (Plan, Uygulanmayacak)

Aşağıdaki değişiklikler **plan olarak** belirtilir; bu aşamada kod değiştirilmez:

1. `dpi-module/src/goodbyedpi.rs` — Yeni `GoodbyeDPIMotor` struct'ı, `DpiMotor` trait'i uygular.
2. `dpi-module/src/lib.rs` — `GoodbyeDPIMotor` re-export'ı eklenir.
3. `src-tauri/src/lib.rs` — `AppState` içinde `goodbyedpi_motor: Option<GoodbyeDPIMotor>` alanı; `dpi_motor_baslat` ve `dpi_motor_durdur` `GoodbyeDPI` tipini kabul eder.
4. `src/lib/api.ts` — `goodbyedpiStart`, `goodbyedpiStop`, `goodbyedpiStatus` wrapper'ları eklenir.
5. `src/pages/` — GoodbyeDPI ekranı (başlat/durdur/durum) eklenir.
6. `tauri.conf.json` — `resources` dizinine GoodbyeDPI ikili dosyaları eklenir.

### 3.3 Güvenlik Gereksinimleri (GoodbyeDPI)

- Yönetici izni gerekir (WinDivert sürücüsü yüklemesi ve ağ filtresi için).
- UAC kabul/red ayrı hata olarak image edilmeli.
- Sürücü yükleme işlemi kullanıcı onayı gerektirir; onay verilmezse `uac_cancelled` hatası döner.
- `--debug-exit` gibi desteklenmeyen parametreler whitelist'te tutulmamalı (zaten `config.rs:79` bu korumayı içerir).

---

## 4. Zapret2 Entegrasyon Planı

Zapret2, bol-van tarafından geliştirilen WinDivert tabanlı bir DPI engelleme motorudur. Resmi deposu: `https://github.com/bol-van/zapret2`.

### 4.1 Mevcut Sorunların Analizi (`zapret2.rs`)

| Satır | Sorun | Açıklama |
|-------|-------|----------|
| `zapret2.rs:306-312` | False-positive başarı | `zapret.exe -status` başlatılır, 500 ms sonra process yaşıyorsa "driver loaded" gibi davranılır. `-status` bir durum sorgusu, motor başlatma değil. |
| `zapret2.rs:74-142` | Eksik sürücü doğrulama | Executable, klasör ve Lua dosyaları kontrol edilir ama WinDivert `.sys`/`.dll` ve SCM driver durumu kontrol edilmez. |
| `zapret2.rs:306` | Relative executable | `zapret.exe` göreli path; `process.rs:16` `current_dir` ayarlanmaz, CWD'ye bağlı. |
| `zapret2.rs:341-348` | Kullanılmayan sabitler | `-install`, `-remove` desteklenen parametre listesinde ama başlatma akışında kullanılmıyor. |
| `process.rs:33-48` | Zorla durdurma | `taskkill /PID /F /T` kullanılır; child handle saklanmaz, driver cleanup yok. |

### 4.2 Gerekli Ön Koşullar (Analiz Seviyesinde)

1. **Upstream WinCore X Zapret2 build:** `.github/workflows/build.yml` workflow'dan `winws2.exe` ve WinDivert DLL/SYS dosyaları edinilmeli (indirme bu aşamada yapılmaz, sadece planlanır).
2. **Mimari:** x64 hedefli; x86/ARM64 sonraki aşamalar.
3. **Lua dosyaları:** `zapret-lib.lua`, `lua/in.lua`, `lua/out.lua` paketlenmeli.
4. **Sürücü klasörü:** `\Program Files\WinCore X\xecdi` (veya resource dir altındaki eşdeğer) içine WinDivert dosyaları kopyalanmalı.
5. **Başlatma parametresi:** `-status` yerine gerçek motor başlatma parametresi kullanılmalı (upstream belgelemesine göre).
6. **SCM durumu:** WinDivert servisinin yüklü yüklü olmadığı `sc query` veya benzeri ile sorgulanmalı.

### 4.3 Kod Seviyesinde Gerekli Değişiklikler (Plan, Uygulanmayacak)

1. `dpi-module/src/zapret2.rs` — `baslat()` metodu gerçek motor başlatma parametresi ile yeniden yazılır; `-status` yerine doğru CLI kullanılır. Başarı sinyali WinDivert/SCM driver durumu üzerinden doğrulanır.
2. `dpi-module/src/zapret2.rs` — `surucuyu_dogrula()` WinDivert `.sys`/`.dll` varlığı ve SCM driver durumunu kontrol eder.
3. `dpi-module/src/process.rs` — `baslat_surec` child handle'ı döndürür veya saklar; `durdur_surec` kontrollü durdurma (timeout + exit code) uygular.
4. `dpi-module/src/config.rs` — `zapret_executable` mutlak resource path üzerinden çözümlenir.
5. `tauri.conf.json` — `resources` dizinine Zapret2 çalıştırılabilir dosyaları ve WinDivert dosyaları eklenir.
6. `src/lib/api.ts` — `zapret2Start`, `zapret2Stop`, `zapret2Status` wrapper'ları (zaten komut kayıtlı, frontend wrapper eksik).
7. `src/pages/` — Zapret2 ekranı eklenir.

### 4.4 Güvenlik Gereksinimleri (Zapret2)

- Yönetici izni gerekir (sürücü yükleme için).
- `dpi_motor_baslat` komutunda `admin_gerekli` parametresi backend gerekliliğinden türetilmeli, çağrıdan boş boolean gelmemeli.
- UAC reddi `uac_cancelled` olarak ayrı hata kodu ile image edilmeli.
- WinDivert sürücüsü sadece bu uygulamanın kurulumuna ait olduğu doğrulanırsa yönetilir; başka uygulamalarla çakışma riski değerlendirilmeli.
- SHA-256 hash ve Authenticode imza doğrulaması yapılmalı.

---

## 5. UAC ve Sürücü Güvenliği

### 5.1 UAC Gereksinimleri

Her iki motor da (Zapret2 ve GoodbyeDPI) ağ filtresi kurmak için WinDivert sürücüsü yüklemesi gerektirir. Bu işlem yönetici izni gerektirir.

| İşlem | UAC Gerekli mi | Not |
|-------|---------------|-----|
| Sürücü yükleme (`-install`) | Evet | SCM üzerinden servis yükleme |
| Motor başlatma | Evet | WinDivert filtresi etkinleştirme |
| Motor durdurma | Hayır (ama sürücü kaldırma için evet) | Süreç sonlandırma |
| Sürücü kaldırma (`-remove`) | Evet | SCM üzerinden servis kaldırma |

### 5.2 UAC Akışı (Plan)

1. Kullanıcı "Başlat" düğmesine basar.
2. Frontend `admin_gerekli: true` ile `dpi_motor_baslat` çağırır.
3. Backend `IsUserAnAdmin()` kontrol eder; yoksa `YetkiYetersiz` hatası döner.
4. UAC elevations için `powershell.rs`'teki `run_elevated` kalıbı kullanılmalı (RunAs ile elevated PowerShell).
5. UAC kullanıcı tarafından reddedilirse `ApiError::uac_cancelled()` döner (hata kodu 1223 / "iptal").
6. UAC kabul edilirse elevated işlem başlatılır; çıkış kodu kontrol edilir.

### 5.3 WinDivert Sürücü Yönetimi

| Eylem | Güvenlik İlkesi |
|-------|----------------|
| Sürücü yükleme | Sadece bu uygulamanın paketlediği, imzalanmış sürücü |
| Sürücü kaldırma | Sadece bu uygulama kurduysa ve kullanıcı onayıyla |
| Diğer uygulamaların sürücüsü | Hiçbir zaman touched edilmez |
| Secure Boot | Devre dışı bırakılmamalı; imzalı sürücü gerekli |
| Defender/EDR | Devre dışı bırakılmamalı; uyumluluk test edilir |

### 5.4 Kaynak Bütünlük (SHA-256 / İmza)

`validator.rs`'teki `validate_executable_exists` sadece `Path::exists()` yapar. Güvenli dağıtım için:

1. Her ikili dosya için SHA-256 hash'i manifestte saklanır.
2. Kurulum/çalıştırma öncesi hash doğrulanır; eşleşmezse fail-closed (çalıştırılmaz).
3. Varsa Authenticode publisher imzası doğrulanır.
4. Arşiv çıkarması sırasında path traversal koruması yapılır.
5. Atomik staging ve rollback mekanizması hazır bulundurulur.

---

## 6. Lisans ve Dağıtım Gereksinimleri

### 6.1 Bileşen Lisansları

| Bileşen | Lisans (tahmini, doğrulanmalı) | Dağıtılabilir mi |
|---------|-------------------------------|------------------|
| WinCore X Lite (bu proje) | Proje lisansı (`license.txt`) | ✅ Kendi kodumuz |
| Zapret2 | bol-van repo lisansı (doğrulanmalı) | ⚠️ Kontrol gerekli |
| GoodbyeDPI | ValdikSS repo lisansı (doğrulanmalı) | ⚠️ Kontrol gerekli |
| WinDivert | GPL / özel lisans (doğrulanmalı) | ⚠️ Kontrol gerekli |
| Tauri | MIT/Apache | ✅ |
| React | MIT | ✅ |
| Windows-sys | MIT/Apache | ✅ |

### 6.2 Dağıtım Seçenekleri

| Seçenek | Açıklama | Avantaj | Dezavantaj |
|---------|----------|---------|------------|
| **GitHub'a dahil etme** | Motor dosyaları repoya eklenir | Basit | Repo büyür, lisans uygunluğu sorunlu |
| **Kurulum sırasında indirme** | NSIS kurucusu motor dosyalarını indirir | Repo temiz, güncelleme kolay | Ağ gerekli, offline kurulum zor |
| **Portable yan paket** | Motor dosyaları ayrı zip olarak dağıtılır | Kullanıcı seçimi | İki indirme, karmaşık |
| **Resource olarak paketleme** | `tauri.conf.json` resources'a eklenir | Tek dosya, offline | Installer büyür, lisans sorunu |

**Öneri:** Kurulum sırasında indirme (seçenek 2) veya portable yan paket (seçenek 3), lisans ve boyut nedenleriyle. Resource olarak paketleme (seçenek 4) de mümkün ancak installer boyutunu önemli ölçüde artırır.

### 6.3 Üçüncü Taraf Lisans Ayırtımı

Dağıtım sırasında şunlar net olarak belirtilmeli:
- WinCore X Lite kendi kodu (proje lisansı)
- Zapret2 / GoodbyeDPI (upstream lisansı, koddan bağımsız)
- WinDivert (sürücü lisansı)
- Tauri/React/Windows-sys (dependency lisansları, zaten bağımlılık listesinde)

---

## 7. Test Senaryoları

### 7.1 Otomatik Testler (Kod Seviyesinde)

| Test | Açıklama | Beklenen Sonuç |
|------|----------|----------------|
| `dpi_module_missing_executable` | `zapret.exe` yoksa `baslat()` `ExecutableBulunamadi` döner | `Err` |
| `dpi_module_goodbyedpi_unsupported` | `dpi_motor_baslat(GoodbyeDPI, ...)` `unsupported` döner | `Err` |
| `dpi_module_false_positive_prevention` | `-status` başarıyla "driver loaded" sayılmaz | Mantıksal inceleme |
| `dpi_validator_hash_mismatch` | Yanlış hash'li dosya reddedilir | `Err` |
| `dpi_uac_cancelled` | UAC reddi `uac_cancelled` hatası | `Err` with code `uac_cancelled` |
| `dpi_concurrent_motors` | Zapret2 ve GoodbyeDPI bağımsız çalışır (gelecek) | Her ikisi de başlatılabilir |

### 7.2 Gerçek Windows Masaüstü Kabul Testleri (Yapılmayacak, Plan Olarak)

| Test | Açıklama | Ortam |
|------|----------|-------|
| T1 | Windows 10 x64 — Zapret2 başlat/durdur | Gerçek PC |
| T2 | Windows 11 x64 — GoodbyeDPI başlat/durdur | Gerçek PC |
| T3 | UAC kabul/red — her iki motor | Gerçek PC |
| T4 | Diğer WinDivert uygulaması açıkken çakışma | Gerçek PC |
| T5 | Normal kapanış, crash, zorla kapatma sonrası durum | Gerçek PC |
| T6 | Reboot sonrası sürücü durumu | Gerçek PC |
| T7 | Defender/EDR açıkken sürücü yükleme | Gerçek PC |
| T8 | Secure Boot etkinken imzasız sürücü | Gerçek PC (negatif test) |

Bu testler **bu aşamada yapılmayacaktır**; gerçek motor dosyaları ve Windows ortamı gerekir.

---

## 8. Uygulama Aşamalarının Srası

### Önerilen Sıralama

| Adım | Açıklama | Öncelik | Bağımlılık |
|------|----------|---------|------------|
| 1 | Upstream Zapret2/GoodbyeDPI sürümünü seç ve sabitle | Yüksek | Yok |
| 2 | Lisans uygunluğu değerlendir (upstream lisansları oku) | Yüksek | Adım 1 |
| 3 | `tauri.conf.json` resources yapılandırmasını planla | Yüksek | Adım 1 |
| 4 | `GoodbyeDPIMotor` implementasyonunu ekle (kod) | Orta | Adım 1, 2 |
| 5 | `Zapret2Motor::baslat()` false-positive'ını düzelt | Yüksek | Adım 1 |
| 6 | WinDivert SCM durumu sorgulaması ekle | Yüksek | Adım 1 |
| 7 | SHA-256 / imza doğrulama ekle | Yüksek | Adım 1 |
| 8 | UAC akışını `run_elevated` kalıbına entegre et | Yüksek | Adım 1 |
| 9 | Frontend wrapper'ları ve UI sayfası ekle | Orta | Adım 4, 5 |
| 10 | Gerçek Windows masaüstü testleri | Kritik | Adım 1-9 tamamlanmış olmalı |

### Kritsel Engeller (Blockers)

1. **Runtime dosyaları yok:** `zapret.exe` / `goodbyedpi.exe` ve WinDivert dosyaları repoda yok, bundle'da yok. Bu dosyalar olmadan motor çalıştırılamaz.
2. **Frontend yok:** DPI için hiçbir UI veya API wrapper'ı yok; kullanıcı motoru başlatamaz.
3. **False-positive başarı:** Zapret2'nin `-status` parametresiyle "çalışıyor" gibi yanlış rapor vermesi, güvenlik açığıdır.
4. **Lisans belirsizliği:** Upstream lisansları henüz incelenmemiş; dağıtım izni unclear.

---

## 9. Sonuç

DPI modülü, tipler, trait, validator ve işlem yönetimi gibi altyapıyı tamamlamıştır ancak **gerçek motor entegrasyonu henüz başlamamıştır**. Zapret2 implementasyonu exists ancak false-positive başarı sinyali ve eksik WinDivert doğrulama ile kullanılamaz. GoodbyeDPI sadece enum değer ve config sabitiyle iskelet seviyesindedir.

**Bu raponun amacı yalnızca analiz ve plan sunmaktır.** Kod değişikliği yapılmamıştır. Gerçek entegrasyon için yukarıdaki 10 adımlık sıralama izlenmelidir ve Adım 10 (gerçek Windows testleri) öncesinde tüm kod seviyesinde değişiklikler tamamlanmalıdır.
