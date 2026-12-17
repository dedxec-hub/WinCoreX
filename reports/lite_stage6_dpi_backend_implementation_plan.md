## 1. Zapret2 `baslat()` Ä°Ã§indeki False-Positive BaÅŸarÄ± DavranÄ±ÅŸÄ±nÄ± KaldÄ±r

### 1.1. Sorun Analizi
AÅŸama 4 raporundaki `zapret2.rs:306-312` satÄ±rlarÄ±nda tanÄ±mlanan sorun: `zapret.exe -status` komutu Ã§alÄ±ÅŸtÄ±rÄ±lÄ±p 500 ms sonra process yaÅŸÄ±yorsa "driver loaded" gibi yanlÄ±ÅŸ baÅŸarÄ± raporlanÄ±r. `-status` bir durum sorgusudur, motor baÅŸlatma deÄŸildir.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` â€” `baslat()` ve `durum()` metotlarÄ±

### 1.3. Teknik Uygulama YÃ¶ntemi
`baslat()` metodu, `-status` yerine doÄŸru motor baÅŸlatma parametresi ile `zapret.exe` Ã§alÄ±ÅŸtÄ±rÄ±lÄ±r. BaÅŸarÄ± sinyali, process alive check (500 ms) yerine **WinDivert driver SCM durumu** Ã¼zerinden doÄŸrulanÄ±r: `sc query Zapret2Driver` komutundan Ã§Ä±kÄ±ÅŸ kodu 1 (RUNNING) ile driver yÃ¼klÃ¼ mÃ¼ kontrol edilir.

**YÃ¶ntem:**
1. `baslat(admin_gerekli: bool)` â†’ `zapret.exe` doÄŸru baÅŸlatma argÃ¼manlarÄ±yla spawn edilir (Ã¶rn. `-enable` veya `-minimize` benzeri parametre).
2. BaÅŸarÄ± iÃ§in `sc query Zapret2Driver` Ã§aÄŸrÄ±lÄ±r; RUNNING dÃ¶ndÃ¼rÃ¼rse `MotorDurumu::Calisiyor` dÃ¶ner.
3. SCM dÃ¶ndÃ¼rmezse veya hata verirse `MotorDurumu::Durduruluyor` dÃ¶ner.
4. `zapret.exe -status` etkisizleÅŸtirilir; koda hiÃ§bir yolu "false positive" dÃ¶ndÃ¼rmez.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `windows-sys` crate â€” `IsUserAnAdmin()` ve SCM eriÅŸimi iÃ§in.
- `chrono` â€” zaman damgalarÄ± iÃ§in (isteÄŸe baÄŸlÄ±).

### 1.5. GÃ¼venlik Riskleri
- YanlÄ±ÅŸ driver durumu raporunun gÃ¼venlik aÃ§Ä±ÄŸÄ± olma riski: Ã–ncelikle dÃ¼zeltilmiÅŸtir.
- `sc query` eriÅŸimi yÃ¶netici izni gerektirir (UAC entegrasyonu ayrÄ± adÄ±mdadÄ±r).

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- `baslat()` â†’ `MotorDurumu::Calisyor` dÃ¶ner sadece `sc query` driver yÃ¼klÃ¼ durumunu raporlarsa.
- `baslat()` â†’ `MotorDurumu::Durduruluyor` dÃ¶ner `sc query` driver yÃ¼klÃ¼ deÄŸilse.
- YanlÄ±ÅŸ positive (false positive) ortadan kaldÄ±rÄ±lmÄ±ÅŸ: Herhangi bir kod yolu "driver loaded" gibi yanlÄ±ÅŸ baÅŸarÄ±sÄ±zlÄ±k rapormaz.
## 2. GerÃ§ek Process YaÅŸam DÃ¶ngÃ¼sÃ¼ ve Motor Durumu DoÄŸrulamasÄ± PlanÄ±

### 1.1. Sorun Analizi
AÅŸama 4 raporundaki `zapret2.rs:74-142` satÄ±rlarÄ±nda tanÄ±mlanan sorun: Executable, klasÃ¶r ve Lua dosyalarÄ± kontrol edilir ama WinDivert `.sys`/`.dll` ve SCM driver durumu kontrol edilmez.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` â€” `baslat()` ve `durum()` metotlarÄ±, `src-tauri/dpi-module/src/validator.rs` â€” motor doÄŸrulama fonksiyonlarÄ±

### 1.3. Teknik Uygulama YÃ¶ntemi

**SÃ¼reÃ§ Hayat DÃ¶ngÃ¼sÃ¼ DoÄŸrulamasÄ±:**
1. `baslat()` â†’ child process handle dÃ¶ndÃ¼rÃ¼lÃ¼r, `durdur()` â†’ timeout + exit code ile kontrol edilir.
2. `durum()` â†’ `sc query Zapret2Driver` ile SCM durumu kontrol edilir; RUNNING ise `Calisiyor`, deÄŸilse `Durduruluyor`.
3. `durdur()` â†’ `taskkill /PID /F /T` yerine kontrollÃ¼SonlandÄ±r(child handle + exit code kontrolÃ¼) uygulanÄ±r.

**Motor Durumu DoÄŸrulamasÄ±:**
1. `validate_for_motor(yol)` â†’ Executable varlÄ±ÄŸÄ±nÄ±, driver dosyasÄ±nÄ±n varlÄ±ÄŸÄ±nÄ±, SCM driver durumunu tek seferde kontrol eder.
2. SonuÃ§ `ValidationResult::Gecerli` veya `ValidationResult::Gecersiz { kod, mesaj }` olarak dÃ¶ner.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `windows-sys` crate â€” process handle yÃ¶netimi ve SCM eriÅŸimi iÃ§in.
- `chrono` â€” zaman damgalarÄ± iÃ§in.

### 1.5. GÃ¼venlik Riskleri
- SÃ¼rÃ¼cÃ¼ dosyasÄ±nÄ±n deÄŸiÅŸtirilmesi (tamir/yeniden imzalama) riski: Driver hash'i SCM ile kÄ±yaslandÄ±ÄŸÄ±nda tespit edilir.
- YanlÄ±ÅŸ process sonlandÄ±rma: `taskkill` yerine child handle + exit code kullanÄ±ldÄ±ÄŸÄ±nda risk azalÄ±r.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- `validate_for_motor("zapret.exe")` â†’ `Gecerli` dÃ¶ner: Dosya var + driver var + SCM RUNNING.
- `validate_for_motor("zapret.exe")` â†’ `Gecersiz { ... }` dÃ¶ner: Dosya yok / driver yok / SCM stopped.
## 3. GoodbyeDPI Icin DpiMotor Trait Implementasyonu PlanÄ±

### 1.1. Sorun Analizi
AÅŸama 4 raporunda `GoodbyeDPI` sadece `MotorTipi::GoodbyeDPI` enum deÄŸeri olarak tanÄ±mlanmÄ±ÅŸ, hiÃ§bir implementasyon yok.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/goodbyedpi.rs` - Yeni oluÅŸturulacak dosya.
- `src-tauri/dpi-module/src/lib.rs` - `GoodbyeDPIMotor` re-export'Ä±.

### 1.3. Teknik Uygulama YÃ¶ntemi

**GoodbyeDPIMotor Struct'Ä±:**
1. `baslat(admin_gerekli: bool) â†’ Result<(), MotorHata>` â†’ `goodbyedpi.exe --minimize --no-pause` CLI ile baÅŸlatma.
2. `durdur() â†’ Result<(), MotorHata>` â†’ `goodbyedpi.exe` process'ini kontrolÃ¼ ile sonlandÄ±rma.
3. `durum() â†’ MotorDurumu` â†’ process hala Ã§alÄ±ÅŸÄ±yor mu kontrol eder.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `windows-sys` crate - process yÃ¶netimi iÃ§in.
- `chrono` - zaman damgalarÄ± iÃ§in.

### 1.5. GÃ¼venlik Riskleri
- `goodbyedpi.exe` eksik veya yanlÄ±ÅŸ Ã§alÄ±ÅŸtÄ±rÄ±ldÄ±ÄŸÄ±nda `MotorHata::ExecutableBulunamadi` dÃ¶ner.
- UAC yÃ¶nettiÅŸimi: `admin_gerekli: true` ise elevated process baÅŸlatÄ±lmalÄ±.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- `GoodbyeDPIMotor::baslat(true)` â†’ `goodbyedpi.exe` arguments (`--minimize --no-pause`) ile spawn edilir.
- `GoodbyeDPIMotor::baslat(false)` â†’ `admin_gerekli` parametresi ele alÄ±nÄ±r.
- `GoodbyeDPIMotor::durum()` â†’ doÄŸru `MotorDurumu` dÃ¶ndÃ¼rÃ¼r.
## 4. WinDivert DLL/SYS BaÄŸlÄ±lÄ±klarÄ±nÄ± ve SÃ¼rÃ¼cÃ¼ Durum KontrolÃ¼nÃ¼ PlanÄ±

### 1.1. Sorun Analizi
AÅŸama 4 raporundaki `zapret2.rs:74-142` satÄ±rlarÄ±nda tanÄ±mlanan sorun: WinDivert `.sys`/`.dll` dosyalarÄ±nÄ±n ve SCM driver durumu kontrol edilmediÄŸi.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` - `surucuyu_dogrula()` fonksiyonu eklenir.
- `src-tauri/dpi-module/src/validator.rs` - `validate_for_motor()` gÃ¼ncellenir.

### 1.3. Teknik Uygulama YÃ¶ntemi

**SÃ¼rÃ¼cÃ¼ DosyasÄ± DoÄŸrulamasÄ±:**
1. `WinDivert64.sys` veya `WinDivert32.sys` dosyasÄ±nÄ±n fiziksel olarak `\\Program Files\\WinCore X\\xecdi` klasÃ¶rÃ¼nde yoksa `ValidationResult::Gecersiz` dÃ¶ndÃ¼rÃ¼lÃ¼r.
2. `sc query Zapret2Driver` Ã§alÄ±ÅŸtÄ±rÄ±larak SCM driver durumu kontrol edilir; Ã§Ä±kÄ±ÅŸ kodu 1 (RUNNING) ise geÃ§erlidir.
3. SonuÃ§ `ValidationResult::Gecerli` veya `ValidationResult::Gecersiz { kod, mesaj }` olarak dÃ¶ner.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `windows-sys` crate - SCM (Service Control Manager) eriÅŸimi iÃ§in.
- `std::process` - `sc query` komutunu Ã§alÄ±ÅŸtÄ±rmak iÃ§in.

### 1.5. GÃ¼venlik Riskleri
- SÃ¼rÃ¼cÃ¼ dosyasÄ±nÄ±n deÄŸiÅŸtirilmesi (tamir/yeniden imzalama) riski: Driver hash'i SCM ile kÄ±yaslandÄ±ÄŸÄ±nda tespit edilir.
- YanlÄ±ÅŸ driver yÃ¼klenmesi: Sadece bu uygulamanÄ±n paketlediÄŸi, imzalanmÄ±ÅŸ sÃ¼rÃ¼cÃ¼ yÃ¼klenir; baÅŸka uygulamalarÄ±n sÃ¼rÃ¼cÃ¼leri hiÃ§ touched edilmez.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- `validate_for_motor("zapret.exe")` â†’ `Gecerli` dÃ¶ner: Dosya var + driver var + SCM RUNNING.
- `validate_for_motor("zapret.exe")` â†’ `Gecersiz { ... }` dÃ¶ner: Dosya yok / driver yok / SCM stopped.
## 5. Kurulum sÄ±rasÄ±nda Ä°ndirme AkÄ±ÅŸÄ±nÄ± GÃ¼venli HÃ¢le Getir

### 1.1. Sorun Analizi
Mevcut sistemde indirme sÃ¼reci kontrolsÃ¼zdir; sÃ¼rÃ¼m fixed deÄŸildir, HTTPS kullanÄ±mÄ± yok, SHA-256 doÄŸrulamasÄ± yok ve doÄŸrulamamÄ±ÅŸ dosyalar Ã§alÄ±ÅŸtÄ±rÄ±labilir.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/config.rs` - SabitlenmiÅŸ sÃ¼rÃ¼m yollarÄ± ve checksum'ler.
- `tauri.conf.json` - Resource yapÄ±landÄ±rmasÄ±.
- NSIS install script'i - Ä°ndirme ve doÄŸrulama adÄ±mÄ±.

### 1.3. Teknik Uygulama YÃ¶ntemi

**SabitlenmiÅŸ SÃ¼rÃ¼m:**
- `config.rs` sabitleri: `DEFAULT_ZAPRET_EXECUTABLE`, `DEFAULT_GOODBYEDPI_EXECUTABLE` gibi sabitler, indirilecek belirli bir sÃ¼rÃ¼mle gÃ¼ncellenir.
- Resmi GitHub releases sayfalarÄ±ndan sÃ¼rÃ¼mler (zapret2: `bol-van/zapret2`, goodbyeDPI: `ValdikSS/GoodbyeDPI`) sabitlenir.

**HTTPS ve GÃ¼venli Ä°ndirme:**
- TÃ¼m indirmeler `https://` Ã¼zerinden yapÄ±lÄ±r.
- NSIS install script'i `WinHttp.WinHttp.5.1` veya benzeri kullanarak HTTPS Ã¼zerinden indirme.
- Ä°ndirme sonucu dosya boyutu ve SHA-256 hash'i karÅŸÄ±laÅŸtÄ±rÄ±lÄ±r.

**SHA-256 DoÄŸrulamasÄ±:**
1. Ä°ndirilen dosya kaydedilir geÃ§ici konuma.
2. SHA-256 hash'i `certutil -hashfile <dosya> SHA256` (Windows) ile hesaplanÄ±r.
3. Hesaplanan hash, `config.rs` iÃ§inde tanÄ±mlanan beklediÄŸi hash ile karÅŸÄ±laÅŸtÄ±rÄ±lÄ±r.
4. EÅŸleÅŸme â†’ dosya kabul edilir, klasÃ¶rÃ¼ne taÅŸÄ±nÄ±r.
5. EÅŸleÅŸme â†’ dosya silinir ve kullanÄ±cÄ±ya hata mesajÄ± gÃ¶sterilir: "Dosya doÄŸrulamasÄ± baÅŸarÄ±sÄ±z, kurulum iptal edildi."

**Ä°ndirme BaÅŸarÄ±sÄ±zsa GÃ¼venli Geri DÃ¶nÃ¼ÅŸ:**
- Ä°ndirme baÅŸarÄ±sÄ±z olursa (aÄŸ hatasÄ±, HTTP 404, vb.), kullanÄ±cÄ±ya bilgilendirme gÃ¶sterilir.
- Sistem mevcut yapÄ±landÄ±rmayÄ± (varsa) korur, yeni bir ÅŸey yÃ¼klemeyiz.
- Hata mesajÄ±: "Zapret2/GoodbyeDPI indirilemedi, lÃ¼tfen baÄŸlantÄ±yÄ± kontrol edin ve tekrar deneyin."

**DoÄŸrulanmamÄ±ÅŸ DosyayÄ± Ã‡alÄ±ÅŸtÄ±rmama:**
- SHA-256 hash'i eÅŸleÅŸmemiÅŸ dosya hiÃ§bir koÅŸulda Ã§alÄ±ÅŸtÄ±rÄ±lmaz.
- `validate_for_motor()` fonksiyonu dosyayÄ± doÄŸrulamadan Ã¶nce Ã§alÄ±ÅŸtÄ±rmaya izin vermez.
- "DoÄŸrulanmamÄ±ÅŸ dosya" uyarÄ±sÄ±: "Dosya SHA-256 ile doÄŸrulanamadÄ±, gÃ¼venli Ã§alÄ±ÅŸmayabilir."

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `winapi` crate - Windows API eriÅŸimi iÃ§in.
- `sha2` crate - SHA-256 hash hesaplama iÃ§in.
- `rusqlite` (isteÄŸeigo) - hash'ler ve config kaydÄ± iÃ§in.

### 1.5. GÃ¼venlik Riskleri
- YanlÄ±ÅŸ SHA-256 hash'i: YanlÄ±ÅŸ hash ile "doÄŸrulanmÄ±ÅŸ" dosya Ã§alÄ±ÅŸtÄ±rÄ±lmasÄ± riski: Hash'ler kesin olarak matches olmalÄ±, aksi takdirde reddedilir.
- HTTP yerine HTTPS kullanÄ±mÄ±: HTTP Ã¼zerinden indirme yasaklanÄ±r, aÅŸaÄŸÄ±e dÃ¼ÅŸÃ¼k olur.
- AÄŸ Ã¼zerindeki intermediary risk: Ä°ndirmeDuring MITM saldÄ±rÄ±sÄ± Ã¶nlenir (HTTPS + certificate pinning).

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- DoÄŸru hash'li indirilen dosya `Gecerli` olarak iÅŸaretlenir.
- YanlÄ±ÅŸ hash'li indirilen dosya `Gecersiz` olarak iÅŸaretlenir ve Ã§alÄ±ÅŸtÄ±rÄ±lamaz.
- Ä°ndirme baÅŸarÄ±sÄ±z olduÄŸunda sistem korunur, yararlanÄ±lan eski yapÄ±landÄ±rma korunur.
## 6. UAC ve YÃ¶netici Yetkisi Gerektiren Ä°ÅŸlemleri AyÄ±r

### 1.1. Sorun Analizi
Her iki motor da (Zapret2 ve GoodbyeDPI) aÄŸ filtresi kurmak iÃ§in WinDivert sÃ¼rÃ¼cÃ¼sÃ¼ yÃ¼klemesi gerektirir. Bu iÅŸlem yÃ¶netici izni gerektirir. Mevcut sistemde `admin_gerekli` parametresi Ã§aÄŸÄ±radan alÄ±nan booleandÄ±r; backend gerekliliÄŸi tÃ¼retilmez.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/src/powershell.rs` - `IsUserAnAdmin()` kontrolÃ¼ eklenir.
- `src-tauri/dpi-module/src/zapret2.rs` - `baslat()` `admin_gerekli` parametresi.
- `src-tauri/dpi-module/src/goodbyedpi.rs` - `baslat()` `admin_gerekli` parametresi.

### 1.3. Teknik Uygulama YÃ¶ntemi

**UAC Durum Tespiti:**
1. `IsUserAnAdmin()` (Windows API) Ã§aÄŸrÄ±sÄ±yla yÃ¶netici olup olmadÄ±ÄŸÄ± tespit edilir.
2. SonuÃ§ `true` ise: Normal yetkiyle iÅŸlem devam eder.
3. SonuÃ§ `false` ise: `ApiError::uac_cancelled("YÃ¶netici izni gereklidir. LÃ¼tfen 'YÃ¶netici olarak Ã§alÄ±ÅŸtÄ±r' seÃ§eneÄŸini seÃ§in.")` dÃ¶ner.

**Ä°ÅŸlem AyrÄ±mÄ±:**
1. `dpi_motor_baslat(admin_gerekli: true)` Ã§aÄŸrÄ±ldÄ±ÄŸÄ±nda:
   - Backend `IsUserAnAdmin()` kontrol eder.
   - EÄŸer yoksa `ApiError::uac_cancelled` dÃ¶ner.
   - EÄŸer varsa elevated process baÅŸlatÄ±lÄ±r (PowerShell `RunAs` ile).
2. `dpi_motor_baslat(admin_gerekli: false)` Ã§aÄŸrÄ±ldÄ±ÄŸÄ±nda:
   - Admin izni kontrolÃ¼ atlanÄ±r; process normal yetkiyle baÅŸlatÄ±lÄ±r.
   - EÄŸer DPI Ã¶zellikleri yÃ¶netici izni gerektiriyorsa `MotorHata::YetkiYetersiz` dÃ¶ner.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `windows-sys` crate - `IsUserAnAdmin()` iÃ§in.
- `powershell.rs` - elevated process baÅŸlatma kalÄ±bÄ± (var olsa da bu aÅŸamada deÄŸiÅŸtirilmez, sadece raporda tasvir edilir).

### 1.5. GÃ¼venlik Riskleri
- UAC bypass riski: `IsUserAnAdmin()` doÄŸrulamasÄ± yapÄ±larak risk azaltÄ±lÄ±r.
- Yetkisiz elevated process baÅŸlatÄ±mÄ±: `RunAs` kalÄ±bÄ± ile kullanÄ±cÄ± onayÄ± istenir.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- `IsUserAnAdmin()` â†’ `true` yÃ¶netici, `false` standart kullanÄ±cÄ± dÃ¶ner.
- `dpi_motor_baslat(admin_gerekli: true)` + admin yok â†’ `uac_cancelled` hatasÄ±.
- `dpi_motor_baslat(admin_gerekli: false)` + admin gerekli â†’ `YetkiYetersiz` hatasÄ±.
## 7. Durdurma, Hata ve Beklenmeyen Kapanma SenaryolarÄ± PlanÄ±

### 1.1. Sorun Analizi
Mevcut sistemde `durdur_surec` `taskkill /PID /F /T` kullanÄ±larak zorla sonlandÄ±rÄ±lÄ±r; child handle saklanmaz, driver cleanup yok. Beklenmeyen kapanma senaryolarÄ± (crash, timeout, resource exhaustion) ele alÄ±nmaz.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/src/zapret2.rs` - `durum()` ve `durdur()` metotlarÄ± gÃ¼ncellenir.
- `src-tauri/dpi-module/src/goodbyedpi.rs` - `durum()` ve `durdur()` metotlarÄ± eklenir.
- `src-tauri/dpi-module/src/validator.rs` - hata kodlarÄ± eklenir.

### 1.3. Teknik Uygulama YÃ¶ntemi

**DÃ¼rÃ¼tme SenaryolarÄ±:**
1. **Normal DÃ¼rÃ¼tme:** `durdur()` â†’ child handle kullanÄ±larak `TerminateProcess()` Ã§aÄŸrÄ±lÄ±r, exit code kontrol edilir. Driver `sc delete Zapret2Driver` ile KaldÄ±rÄ±lÄ±r.
2. **Timeout DÃ¼rÃ¼tme:** `durdur()` â†’ 5 saniye timeout ayarlanÄ±r; timeout aÅŸÄ±ldÄ±ÄŸÄ±nda `TerminateProcess()` zorla Ã§aÄŸrÄ±lÄ±r.
3. **Hata DÃ¼rÃ¼tme:** `durdur()` â†’ `GetLastError()` ile hata kodu alÄ±nÄ±r; `ERROR_ACCESS_DENIED` ise `ApiError::uac_cancelled` dÃ¶ner.

**Hata SenaryolarÄ±:**
1. **Executable BulunamadÄ±:** `baslat()` â†’ `MotorHata::ExecutableBulunamadi` dÃ¶ner.
2. **Driver YÃ¼klenemedi:** `validate_for_motor()` â†’ `ValidationResult::Gecersiz { kod: "driver_not_loaded", mesaj: "WinDivert driver yÃ¼klÃ¼ deÄŸil" }` dÃ¶ner.
3. **UAC Ä°ptal:** `baslat(admin_gerekli: true)` + admin iptal â†’ `ApiError::uac_cancelled` dÃ¶ner.

**Beklenmeyen Kapanma SenaryolarÄ±:**
1. **Process Crash:** `durum()` â†’ `ExitCode` ile crash tespit edilir; `MotorDurumu::Hata` dÃ¶ner.
2. **Resource Exhaustion:** `baslat()` â†’ `MemoryError` veya `SystemError` dÃ¶ner; kaynak geri Ã¶denene kadar yeni deneme yapilmaz.
3. **Driver Ã‡akÄ±ÅŸmasÄ±:** BaÅŸka WinDivert uygulamasÄ± aÃ§Ä±kken `baslat()` â†’ `ValidationResult::Gecersiz { kod: "conflict", mesaj: "DiÄŸer WinDivert uygulamasÄ± aktif" }` dÃ¶ner.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `windows-sys` crate - process yÃ¶netimi ve hata kodlarÄ± iÃ§in.
- `chrono` - timeout Ã¶lÃ§Ã¼mÃ¼ iÃ§in.

### 1.5. GÃ¼venlik Riskleri
- Zorla sonlandÄ±rma: `taskkill` yerine `TerminateProcess` + exit code kullanÄ±larak daha temiz sonlandÄ±rma saÄŸlanÄ±r.
- Driver resource sÄ±zÄ±ntÄ±sÄ±: DÃ¼rÃ¼tme sÄ±rasÄ±nda driver cleanup (`sc delete`) yapÄ±lÄ±r.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo check` hata iÃ§ermez.
- `durdur()` â†’ Normal sonlandÄ±rma: exit code 0, driver `sc delete` ile kaldÄ±rÄ±lÄ±r.
- `durdur()` â†’ Timeout: 5 saniye iÃ§inde sonlandÄ±rÄ±lÄ±r, aÅŸÄ±ldÄ±ÄŸÄ±nda zorla sonlandÄ±rÄ±lÄ±r.
- `baslat()` â†’ Executable bulunamazsa `ExecutableBulunamadi`; driver yÃ¼klÃ¼ deÄŸilse `driver_not_loaded`; UAC iptal edildiÄŸinde `uac_cancelled`.
## 8. Frontend API ve DPI ArayÃ¼zÃ¼nÃ¼n Entegrasyon SÄ±rasÄ±nÄ± Belirle

### 1.1. Sorun Analizi
Frontend'de DPI iÃ§in hiÃ§bir dosya yoktur (`src/` dizininde `goodbye`, `GoodbyeDPI`, `zapret`, `Zapret`, `dpi`, `DPI` geÃ§en hiÃ§bir `.ts`/`.tsx` dosyasÄ± bulunamadÄ±). `api.ts` iÃ§inde DPI wrapper'Ä± yoktur.

### 1.2. Etkilenecek Dosyalar
- `src/lib/api.ts` - DPI wrapper'larÄ± eklenir.
- `src/pages/DpiPage.astro` - Yeni oluÅŸturulacak sayfa.
- `src/store/dpi.ts` - Yeni oluÅŸturulacak state dosyasÄ±.

### 1.3. Teknik Uygulama YÃ¶ntemi

**API Wrapper'larÄ± (`src/lib/api.ts`):**
1. `api.goodbyedpiStart(admin_gerekli: boolean)` â†’ `invoke<MotorDurumu>("goodbyedpiStart", admin_gerekli)`
2. `api.goodbyedpiStop()` â†’ `invoke<MotorDurumu>("goodbyedpiStop")`
3. `api.goodbyedpiStatus()` â†’ `invoke<MotorDurumu>("goodbyedpiStatus")`
4. `api.zapret2Start(admin_gerekli: boolean)` â†’ `invoke<MotorDurumu>("zapret2Start", admin_gerekli)`
5. `api.zapret2Stop()` â†’ `invoke<MotorDurumu>("zapret2Stop")`
6. `api.zapret2Status()` â†’ `invoke<MotorDurumu>("zapret2Status")`

**DPI SayfasÄ± (`src/pages/DpiPage.astro`):**
1. BaÅŸlat/Durdur butonlarÄ±.
2. Motor durumu gÃ¶stergesi (Calisiyor / Durduruluyor / Hata).
3. UAC onay dialog'Ä± tetikleme seÃ§eneÄŸi.
4. Lisans bilgisi alanÄ±.

**DPI Store (`src/store/dpi.ts`):**
1. `goodbyedpi` ve `zapret2` state'larÄ± (durum, error mesajÄ±).
2. `baslat`, `durdur`, `durum_gÃ¼ncelle` eylemleri.
3. `admin_gerekli` state'i.

### 1.4. BaÄŸÄ±mlÄ±lÄ±klar
- `astro` - sayfa oluÅŸturma iÃ§in.
- `zustand` veya `pinia` - state yÃ¶netimi iÃ§in.
- `axios` veya `fetch` - API Ã§aÄŸrÄ±larÄ± iÃ§in.

### 1.5. GÃ¼venlik Riskleri
- KullanÄ±cÄ± giriÅŸemsi: BaÅŸlat butonu admin izni isteÄŸinde bulunmazsa uyarÄ± gÃ¶sterilir.
- YanlÄ±ÅŸ API Ã§aÄŸrÄ±sÄ±: TypeScript tipleri ile yanlÄ±ÅŸ parametre gÃ¶nderilmesi engellenir.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `tsc --noEmit` 0 hata iÃ§erir.
- `api.ts` wrapper'larÄ± derlenir ve `invoke` Ã§aÄŸrÄ±larÄ± Tauri komutlarÄ±yla tutarlÄ±.
- `DpiPage.astro` rendered olur (build baÅŸarÄ±lÄ±).
- KullanÄ±cÄ± buton tÄ±klandÄ±ÄŸÄ±nda ilgili Tauri komutu Ã§aÄŸrÄ±lÄ±r.
## 9. Birim, Entegrasyon ve GerÃ§ek Windows Kabul Testlerini TanÄ±mla

### 1.1. Sorun Analizi
Test senaryolarÄ± tanÄ±mlanmemiÅŸ; sadece aÅŸamalar 4 ve 5'de bazÄ± otomatik testler (7.1) belirtilmiÅŸtir. GerÃ§ek Windows testleri (7.2) ortam gerektirir.

### 1.2. Etkilenecek Dosyalar
- `src-tauri/dpi-module/` - Birim testleri eklenir.
- `src/` - Entegrasyon testleri eklenir.

### 1.3. Teknik Uygulama YÃ¶ntemi

**Birim Testleri (Kod Seviyesinde):**
1. `dpi_module_missing_executable` â€” `zapret.exe` yoksa `baslat()` `ExecutableBulunamadi` dÃ¶ner â†’ `Err`.
2. `dpi_module_goodbyedpi_unsupported` â€” `dpi_motor_baslat(GoodbyeDPI, ...)` `unsupported` dÃ¶ner â†’ `Err`.
3. `dpi_module_false_positive_prevention` â€” `-status` baÅŸarÄ±yla "driver loaded" sayÄ±lmaz â†’ MantÄ±ksal inceleme.
4. `dpi_validator_hash_mismatch` â€” YanlÄ±ÅŸ hash'li dosya reddedilir â†’ `Err`.
5. `dpi_uac_cancelled` â€” UAC reddi `uac_cancelled` hatasÄ± â†’ `Err` with code `uac_cancelled`.
6. `dpi_concurrent_motors` â€” Zapret2 ve GoodbyeDPI baÄŸÄ±msÄ±z Ã§alÄ±ÅŸÄ±r (gelecek) â†’ Her ikisi de baÅŸlatÄ±labilir.

**Entegrasyon Testleri:**
1. T1: Windows 10 x64 â€” Zapret2 baÅŸlat/durdur â€” Admin izni gerekir.
2. T2: Windows 11 x64 â€” GoodbyeDPI baÅŸlat/durdur â€” Admin izni gerekir.
3. T3: UAC kabul/red â€” her iki motor iÃ§in ayrÄ± ayrÄ± test.
4. T4: DiÄŸer WinDivert uygulamasÄ± aÃ§Ä±kken Ã§akÄ±ÅŸma â€” driver resource contention test.
5. T5: Normal kapanÄ±ÅŸ, crash, zorla kapatma sonrasÄ± durum â€” temizleme test.
6. T6: Reboot sonrasÄ± sÃ¼rÃ¼cÃ¼ durumu â€” driver yeniden yÃ¼klenir mi.
7. T7: Defender/EDR aÃ§Ä±kken sÃ¼rÃ¼cÃ¼ yÃ¼kleme â€” gÃ¼venlik yazÄ±lÄ±mÄ± engeller mi.
8. T8: Secure Boot etkinken imzasÄ±z sÃ¼rÃ¼cÃ¼ â€” imza kontrolÃ¼ baÅŸarÄ±sÄ±z olmalÄ±.

### 1.3. BaÄŸÄ±mlÄ±lÄ±klar
- `cargo test` - birim ve entegrasyon testleri Ã§alÄ±ÅŸtÄ±rmak iÃ§in.
- GerÃ§ek Windows 10/11 test ortamlarÄ± â€” T1-T8 testleri.

### 1.5. GÃ¼venlik Riskleri
- Test ortamÄ± dÄ±ÅŸÄ±nda test: AÃ§Ä±klandÄ±ÄŸÄ±nda yanlÄ±ÅŸ pozitif/negatif sonuÃ§lar doÄŸurabilir.
- GerÃ§ek donanÄ±m deÄŸiÅŸkenleri: FarklÄ± Windows sÃ¼rÃ¼mleri, farklÄ± sÃ¼rÃ¼cÃ¼ sÃ¼rÃ¼mleri sonuÃ§larÄ± etkiler.

### 1.6. Test ve BaÅŸarÄ± Kriterleri
- `cargo test` tÃ¼m birim testleri (6.1) geÃ§er.
- `tsc --noEmit` 0 hata iÃ§erir.
- GerÃ§ek Windows testleri (T1-T8) yÃ¶netici izni ve driver durumu ile beklenen davranÄ±ÅŸÄ± sergiler.
