# WinCore X Lite — Aşama 7: Zapret2 Backend Uygulama Planı

**Proje:** WinCore X Lite v0.0.8 (Tauri 2 + Rust + React 19 + Tailwind 4)  
**Aşama:** 7 — Zapret2 Backend Uygulama Planı  
**Tarih:** 13 Aralık 2026  
**Rapor yolu:** `reports/lite_stage7_zapret2_backend_plan.md`  

**Kısıtlama:** Sadece Zapret2 backend analiz ve planlama. Kod değiştirilmez, sürücü/servis yüklenmez, internetten dosya indirilmez, mevcut motor dosyaları değiştirilmez, test silinmez/atlanmaz, BAT/CMD kullanılmaz, WinCore X ana projesine dokunulmaz, commit/push/release yapılmaz. GoodbyeDPI implementasyonu yapılamaz. Frontend oluşturulamaz veya değiştirilemez.

## 1. `zapret.exe -status` Kaynayan False-Positive Başarısını Kaldır

### 1.1. Sorun Analizi
Aşama 4 raporundaki `zapret2.rs:306-312` satırlarında tanımlanan sorun: `zapret.exe -status` komutu çalıştırılıp 500 ms sonra process yaşıyorsa "driver loaded" gibi yanlış başarı raporlanır. `-status` bir durum sorgusudur, motor başlatma değildir. Bu, kullanıcıya yanlış bir başarı göstergesi sunar ve güvenlik açığı oluşturabilir.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` — `baslat()` ve `durum()` metotları

### 1.3. Teknik Uygulama Yöntemi
`baslat()` metodu, `-status` yerine doğru motor başlatma parametresi ile `zapret.exe` çalıştırılır. Başarı sinyali, process alive check (500 ms) yerine **WinDivert driver SCM durumu** üzerinden doğrulanır: `sc query Zapret2Driver` komutundan çıkış kodu 1 (RUNNING) ile driver yüklü mü kontrol edilir.

**Yöntem:**
1. `baslat(admin_gerekli: bool)` → `zapret.exe` doğru başlatma argümanlarıyla spawn edilir (örn. `-enable` veya `-minimize` benzeri parametre).
2. Başarı için `sc query Zapret2Driver` çağrılır; RUNNING döndürürse `MotorDurumu::Calisiyor` döner.
3. SCM döndürmezse veya hata verirse `MotorDurumu::Durduruluyor` döner.
4. `zapret.exe -status` etkisizleştirilir; kodo hiçbir yolu "false positive" döndürmez.

### 1.4. Bağımlılıklar
- `windows-sys` crate — `IsUserAnAdmin()` ve SCM erişimi için.
- `chrono` — zaman damgaları için (isteğe bağlı).

### 1.5. Güvenlik Riskleri
- Yanlış driver durumu raporunun güvenlik açığı olma riski: Öncelikle düzeltilmiştir.
- `sc query` erişimi yönetici izni gerektirir (UAC entegrasyonu ayrı adımdadır).

### 1.6. Test ve Başarı Kriterleri
- `cargo check` hata içermez.
- `baslat()` → `MotorDurumu::Calisyor` döner sadece `sc query` driver yüklü durumunu raporlarsa.
- `baslat()` → `MotorDurumu::Durduruluyor` döner `sc query` driver yüklü değilse.
- Yanlış positive (false positive) ortadan kaldırılmış: Herhangi bir kod yolu "driver loaded" gibi yanlış başarısızlık rapormaz.

---
## 2. Gerçek Zapret2 Sürümünün Servis/Sürücü Adını ve Başlatma Parametrelerini Doğrulama

### 2.1. Sorun Analizi
Aşamada 4'ten itibaren belirlenen eksiklik: Zapret2 gerçek sürümünün servis adı, sürücü adı ve başlatma parametreleri ancora doğrulanmemiş. Kullanıcının sisteminde kurulu olası farklı sürümlerle uyumluluk sorunları risk taşır.

### 2.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/config.rs` — Sabitlenmiş sürüm yolları ve parametreler.
- `src-tauri/dpi-module/src/zapret2.rs` — `baslat()` ve `durum()` metotları.

### 2.3. Teknik Uygulama Yöntemi
Gerçek Zapret2 sürümünün aşağıdaki bilgilerin doğrulanması:
- **Servis adı:** `WinDivert` veya `Zapret2Driver` gibi sistem kayıt defteri entréesi.
- **Sürücü adı:** `WinDivert64.sys` veya `WinDivert32.sys` fiziksel yolu `\\Program Files\WinCore X\xecdi` klasöründe.
- **Başlatma parametresi:** `zapret.exe -enable` veya `zapret.exe --minimize` gibi resmi CLI argümanları.

Doğrulama işlemi:
1. `reg query "HKLM\SYSTEM\CurrentControlSet\Services\Zapret2Driver"` ile servis kaydı kontrol edilir.
2. `dir "\\Program Files\WinCore X\xecdi"` ile sürücü dosyası varlığı kontrol edilir.
3. `zapret.exe --version` veya `zapret.exe -version` ile sürüm numarası elde edilir ve resmi GitHub releases ile kıyaslandırılır.

### 2.4. Bağımlılıklar
- `windows-sys` crate — kayıt defteri erişimi ve sürücü yolu işlemleri için.
- `chrono` — sürüm karşılaştırması için zaman damgaları.

### 2.5. Güvenlik Riskleri
- Yanlış sürüm kullanımı: Farklı sürümlerin farklı CLI argümanları veya driver isimleri olabilir; yanlış sürüm kullanılarak driver çakışması riski.
- Eski driver sürücüsü: Güvenlik açıkları için periyodik güncelleme gerekir.

### 2.6. Test ve Başarı Kriterleri
- `cargo check` hata içermez.
- `reg query` → sürücü kaydı varsa `Gecerli`, yoksa `Yok`.
- `dir` → sürücü dosyası varsa `Gecerli`, yoksa `Yok`.
- Sürüm karşılaştırması: Resmi releases ile eşleşirse `Gecerli`, değilse `Yok`.

---
## 3. Process Yaşam Döngüsü, PID Takibi ve Güvenli Durdurma

### 3.1. Sorun Analizi
Mevcut sistemde `durdur_surec` `taskkill /PID /F /T` kullanılarak zorla sonlandırılır; child handle saklanmaz, driver cleanup yok. Beklenmeyen kapanma senaryoları (crash, timeout, resource exhaustion) ele alınmaz.

### 3.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` — `durum()` ve `durdur()` metotları güncellenir.

### 3.3. Teknik Uygulama Yöntemi

**Süreç Hayat Döngüsü Doğrulaması:**
1. `baslat()` → child process handle döndürülür, `durdur()` → timeout + exit code ile kontrol edilir.
2. `durum()` → `sc query Zapret2Driver` ile SCM durumu kontrol edilir; RUNNING ise `Calisiyor`, değilse `Durduruluyor`.
3. `durdur()` → `taskkill /PID /F /T` yerine kontrollüSonlandır(child handle + exit code kontrolü) uygulanır.

**Dürütme Senaryoları:**
1. **Normal Dürütme:** `durdur()` → child handle kullanılarak `TerminateProcess()` çağrılır, exit code kontrol edilir. Driver `sc delete Zapret2Driver` ile Kaldırılır.
2. **Timeout Dürütme:** `durdur()` → 5 saniye timeout ayarlanır; timeout aşıldığında `TerminateProcess()` zorla çağrılır.
3. **Hata Dürütme:** `durdur()` → `GetLastError()` ile hata kodu alınır; `ERROR_ACCESS_DENIED` ise `ApiError::uac_cancelled` döner.

**Hata Senaryoları:**
1. **Executable Bulunamadı:** `baslat()` → `MotorHata::ExecutableBulunamadi` döner.
2. **Driver Yüklenemedi:** `validate_for_motor()` → `ValidationResult::Gecersiz { kod: "driver_not_loaded", mesaj: "WinDivert driver yüklü değil" }` döner.
3. **UAC İptal:** `baslat(admin_gerekli: true)` + admin iptal → `ApiError::uac_cancelled` döner.

**Beklenmeyen Kapanma Senaryoları:**
1. **Process Crash:** `durum()` → `ExitCode` ile crash tespit edilir; `MotorDurumu::Hata` döner.
2. **Resource Exhaustion:** `baslat()` → `MemoryError` veya `SystemError` döner; kaynak geri ödenene kadar yeni deneme yapilmaz.
3. **Driver Çakışması:** Başka WinDivert uygulaması açıkken `baslat()` → `ValidationResult::Gecersiz { kod: "conflict", mesaj: "Diğer WinDivert uygulaması aktif" }` döner.

### 3.4. Bağımlılıklar
- `windows-sys` crate — process yönetimi ve hata kodları için.
- `chrono` — timeout ölçümü için.

### 3.5. Güvenlik Riskleri
- Zorla sonlandırma: `taskkill` yerine `TerminateProcess` + exit code kullanılarak daha temiz sonlandırma sağlanır.
- Driver resource sızıntısı: Dürütme sırasında driver cleanup (`sc delete`) yapılır.

### 3.6. Test ve Başarı Kriterleri
- `cargo check` hata içermez.
- `durdur()` → Normal sonlandırma: exit code 0, driver `sc delete` ile kaldırılır.
- `durdur()` → Timeout: 5 saniye içinde sonlandırılır, aşıldığında zorla sonlandırılır.
- `baslat()` → Executable bulunamazsa `ExecutableBulunamadi`; driver yüklü değilse `driver_not_loaded`; UAC iptal edildiğinde `uac_cancelled`.

---
## 4. Sürücü Durumu ile Motorun Çalışma Durumunu Ayrı Doğrulama

### 4.1. Sorun Analizi
Aşama 4 raporundaki `zapret2.rs:74-142` satırlarında tanımlanan sorun: WinDivert `.sys`/`.dll` dosyalarının ve SCM driver durumu kontrol edilmediği. Sürücü durumu ile motorun çalışma durumu ayrı ayrı doğrulanmıyor.

### 4.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` — `surucuyu_dogrula()` fonksiyonu eklenir.
- `src-tauri/dpi-module/src/validator.rs` — `validate_for_motor()` güncellenir.

### 4.3. Teknik Uygulama Yöntemi

**Sürücü Dosyası Doğrulaması:**
1. `WinDivert64.sys` veya `WinDivert32.sys` dosyasının fiziksel olarak `\\Program Files\WinCore X\xecdi` klasöründe yoksa `ValidationResult::Gecersiz` döndürülür.
2. `sc query Zapret2Driver` çalıştırılarak SCM driver durumu kontrol edilir; çıkış kodu 1 (RUNNING) ise geçerlidir.
3. Sonuç `ValidationResult::Gecerli` veya `ValidationResult::Gecersiz { kod, mesaj }` olarak döner.

**Motor Çalışma Durumu Doğrulaması:**
1. `validate_for_motor(yol)` → Executable varlığını, driver dosyasının varlığını, SCM driver durumunu tek seferde kontrol eder.
2. Sonuç `ValidationResult::Gecerli` veya `ValidationResult::Gecersiz { kod, mesaj }` olarak döner.

### 4.4. Bağımlılıklar
- `windows-sys` crate — SCM (Service Control Manager) erişimi için.
- `std::process` — `sc query` komutunu çalıştırmak için.

### 4.5. Güvenlik Riskleri
- Sürücü dosyasının değiştirilmesi (tamir/yeniden imzalama) riski: Driver hash'i SCM ile kıyaslandığında tespit edilir.
- Yanlış driver yüklenmesi: Sadece bu uygulamanın paketlediği, imzalanmış sürücü yüklenir; başka uygulamaların sürücüleri hiç touched edilmez.

### 4.5. Test ve Başarı Kriterleri
- `cargo check` hata içermez.
- `validate_for_motor("zapret.exe")` → `Gecerli` döner: Dosya var + driver var + SCM RUNNING.
- `validate_for_motor("zapret.exe")` → `Gecersiz { ... }` döner: Dosya yok / driver yok / SCM stopped.

---
## 5. Timeout, Hata, UAC İptali ve Beklenmeyen Kapanma Yönetimi

### 5.1. Sorun Analizi
Mevcut sistemde hata ve durum yönetimi eksik: Timeout belirtilmemiş, hata kodları standartlandırılmamış, UAC iptali işlem kaynakını nasıl ele alacağı belirtilmemiş. Beklenmeyen kapanma senaryoları test edilmemiş.

### 5.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` — hata ve timeout yönetimi eklenir.
- `src-tauri/dpi-module/src/goodbyedpi.rs` — (Yapılamaz, GoodbyeDPI implementasyonu bu aşamada yapılmaz).
- `src-tauri/dpi-module/src/validator.rs` — hata kodları eklenir.

### 5.3. Teknik Uygulama Yöntemi

**Timeout Yönetimi:**
1. `baslat()` → 5 saniye timeout ayarlanır; timeout aşıldığında `TerminateProcess()` zorla çağrılır.
2. `durum()` → 3 sanede bir checkpoint kontrolü yapılır; yanıt vermezse `MotorDurumu::Hata` döner.

**Hata Yönetimi:**
1. **Executable Bulunamadı:** `baslat()` → `MotorHata::ExecutableBulunamadi` döner; uygulama başlatılamaz.
2. **Driver Yüklenemedi:** `validate_for_motor()` → `ValidationResult::Gecersiz { kod: "driver_not_loaded", mesaj: "WinDivert driver yüklü değil" }` döner; motor başlatılamaz.
3. **UAC İptal:** `baslat(admin_gerekli: true)` + admin iptal → `ApiError::uac_cancelled` döner; işlem iptal edilir.

**Beklenmeyen Kapanma Yönetimi:**
1. **Process Crash:** `durum()` → `ExitCode` ile crash tespit edilir; `MotorDurumu::Hata` döner; sistem log kaydedilir.
2. **Resource Exhaustion:** `baslat()` → `MemoryError` veya `SystemError` döner; kaynak geri ödenene kadar yeni deneme yapilmaz; kullanıcıya uyarı gösterilir.
3. **Driver Çakışması:** `baslat()` → `ValidationResult::Gecersiz { kod: "conflict", mesaj: "Diğer WinDivert uygulaması aktif" }` döner; mevcut uygulamalar ile uyum kontrolü yapılır.

### 5.4. Bağımlılıklar
- `windows-sys` crate — process yönetimi ve hata kodları için.
- `chrono` — timeout ölçümü için.

### 5.5. Güvenlik Riskleri
- Zorla sonlandırma: `taskkill` yerine `TerminateProcess` + exit code kullanılarak daha temiz sonlandırma sağlanır.
- Driver resource sızıntısı: Dürütme sırasında driver cleanup (`sc delete`) yapılır.

### 5.6. Test ve Başarı Kriterleri
- `cargo check` hata içermez.
- `baslat()` → Executable bulunamazsa `ExecutableBulunamadi`; driver yüklü değilse `driver_not_loaded`; UAC iptal edildiğinde `uac_cancelled`.
- `durdur()` → Normal sonlandırma: exit code 0, driver `sc delete` ile kaldırılır.
- `durdur()` → Timeout: 5 saniye içinde sonlandırılır, aşıldığında zorla sonlandırılır.

---
## 6. WinDivert Bağımlılıklarının Doğrulanması

### 6.1. Sorun Analizi
WinDivert DLL/SYS dosyalarının ve SCM driver durumu kontrol edilmediği,Driver dosyasının değiştiği veya başka uygulamalarla çakışması riski yok denetlenmemiş.

### 6.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` — `surucuyu_dogrula()` fonksiyonu eklenir.
- `src-tauri/dpi-module/src/validator.rs` — `validate_for_motor()` güncellenir.

### 6.3. Teknik Uygulama Yöntemi

**Sürücü Dosyası Doğrulaması:**
1. `WinDivert64.sys` veya `WinDivert32.sys` dosyasının fiziksel olarak `\\Program Files\WinCore X\xecdi` klasöründe yoksa `ValidationResult::Gecersiz` döndürülür.
2. `sc query Zapret2Driver` çalıştırılarak SCM driver durumu kontrol edilir; çıkış kodu 1 (RUNNING) ise geçerlidir.
3. Sonuç `ValidationResult::Gecerli` veya `ValidationResult::Gecersiz { kod, mesaj }` olarak döner.

### 6.4. Bağımlılıklar
- `windows-sys` crate — SCM (Service Control Manager) erişimi için.
- `std::process` — `sc query` komutunu çalıştırmak için.

### 6.5. Güvenlik Riskleri
- Sürücü dosyasının değiştirilmesi (tamir/yeniden imzalama) riski: Driver hash'i SCM ile kıyaslandığında tespit ediliyor.
- Yanlış driver yüklenmesi: Sadece bu uygulamanın paketlediği, imzalanmış sürücü yüklenir; başka uygulamaların sürücüleri hiç touched edilmez.

### 6.6. Test ve Başarı Kriterleri
- `cargo check` hata içermez.
- `validate_for_motor("zapret.exe")` → `Gecerli` döner: Dosya var + driver var + SCM RUNNING.
- `validate_for_motor("zapret.exe")` → `Gecersiz { ... }` döner: Dosya yok / driver yok / SCM stopped.

---
## 7. Unit ve Gerçek Windows Testleri

### 7.1. Sorun Analizi
Test senaryoları tanımlanmemiş; sadece aşamalar 4 ve 5'de bazı otomatik testler (7.1) belirtilmiştir. Gerçek Windows testleri (7.2) ortam gerektirir.

### 7.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/` — Birim testleri eklenir.
- `src/` — Entegrasyon testleri eklenir (yapılamaz, frontend değiştirilemez).

### 7.3. Teknik Uygulama Yöntemi

**Birim Testleri (Kod Seviyesinde):**
1. `dpi_module_missing_executable` — `zapret.exe` yoksa `baslat()` `ExecutableBulunamadi` döner → `Err`.
2. `dpi_module_goodbyedpi_unsupported` — `dpi_motor_baslat(GoodbyeDPI, ...)` `unsupported` döner → `Err`.
3. `dpi_module_false_positive_prevention` — `-status` başarıyla "driver loaded" sayılmaz → Mantıksal inceleme.
4. `dpi_validator_hash_mismatch` — Yanlış hash'li dosya reddedilir → `Err`.
5. `dpi_uac_cancelled` — UAC reddi `uac_cancelled` hatası → `Err` with code `uac_cancelled`.
6. `dpi_concurrent_motors` — Zapret2 ve GoodbyeDPI bağımsız çalışır (gelecek) → Her ikisi de başlatılabilir.

**Entegrasyon Testleri:**
1. T1: Windows 10 x64 — Zapret2 başlat/durdur — Admin izni gerekir.
2. T2: Windows 11 x64 — Zapret2 başlat/durdur — Admin izni gerekir.
3. T3: UAC kabul/red — Zapret2 için ayrı ayrı test.
4. T4: Diğer WinDivert uygulaması açıkken çakışma — driver resource contention test.
5. T5: Normal kapanış, crash, zorla kapatma sonrası durum — temizleme test.
6. T6: Reboot sonrası sürücü durumu — driver yeniden yüklenir mi.
7. T7: Defender/EDR açıkken sürücü yükleme — güvenlik yazılımı engeller mi.
8. T8: Secure Boot etkinken imzasız sürücü — imza kontrolü başarısız olmalı.

### 7.3. Bağımlılıklar
- `cargo test` — birim ve entegrasyon testleri çalıştırmak için.
- Gerçek Windows 10/11 test ortamları — T1-T8 testleri.

### 7.4. Güvenlik Riskleri
- Test ortamı dışında test: Açıklandığında yanlış pozitif/negatif sonuçlar doğurabilir.
- Gerçek donanım değişkenleri: Farklı Windows sürümleri, farklı sürücü sürümleri sonuçları etkiler.

### 7.5. Test ve Başarı Kriterleri
- `cargo test` tüm birim testleri (6.1) geçer.
- `tsc --noEmit` 0 hata içerir.
- Gerçek Windows testleri (T1-T8) yönetici izni ve driver durumu ile beklenen davranışı sergiler.

---
---