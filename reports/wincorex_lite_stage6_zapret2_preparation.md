# WinCore X Lite — Aşama 6 Zapret2: Güvenli Hazırlık İncelemesi

## Sonuç

**Hazırlık incelemesi tamamlandı; gerçek entegrasyon ve çalışma doğrulaması açık.** Bu, salt kaynak/paket incelemesidir. Runtime indirilmedi, sahte dosya oluşturulmadı, sürücü yüklenmedi veya sistem değiştirilmedi. Önceki [Aşama 6 raporu](wincorex_lite_stage6_zapret2.md) korunmuştur. Build `target` klasörleri runtime bağımlılığı sayılmadı.

## Eksik bağımlılıkların tam envanteri

Mevcut kod sözleşmesine göre (`src-tauri/dpi-module/src/config.rs:9-18,54-57`; `zapret2.rs:19-20,90-137`):

1. `zapret.exe` — göreli executable adı; depoda yok.
2. `C:\Program Files\WinCore X\xecdi\` — varsayılan runtime klasörü; depoda yok.
3. `xecdi\zapret-lib.lua` — yok.
4. `xecdi\lua\in.lua` — yok.
5. `xecdi\lua\out.lua` — yok.

Mevcut Zapret2 Windows build workflow’u `zapret.exe` değil `winws2.exe` üretir. Aynı workflow WinDivert 2.2.2 paketinden x64 için `WinDivert.dll` + `WinDivert64.sys`, x86 için `WinDivert.dll` + `WinDivert32.sys` çıkarır. Ayrıca artifact’a `killall.exe` ve `cygwin1.dll` kopyalar; bunların uygulamanın seçilecek çalıştırma biçiminde zorunluluğu pinlenmiş release üzerinden doğrulanmalı. Bu dosyaların hiçbiri kaynak depoda yok. Uygulamada mimariye göre asset seçimi veya ARM64 desteği tanımlı değil. [Resmî Zapret2 Windows workflow’u](https://github.com/bol-van/zapret2/blob/master/.github/workflows/build.yml#L2192-L2230)

Kod Lua dosyalarında yalnızca `exists()` kontrolü yapar; içerik, sürüm uyumu ve bütünlük kontrolü yoktur (`zapret2.rs:113-141`).

## Entegrasyonun hazır olduğu kısımlar

- Ortak DPI trait, motor türleri, durum ve hata tipleri: `src-tauri/dpi-module/src/dpi.rs:11-19,30-42,154-170,319-344`.
- `Zapret2Motor` AppState’de oluşturuluyor; status/start/stop/parameter Tauri komutları kaydedilmiş: `src-tauri/src/lib.rs:17-23,73-76,161-179,310-360`.
- Executable, sabit sürücü yolu ve üç Lua dosyasının varlığı başlatma öncesi denetleniyor: `zapret2.rs:74-142,278-298`.
- Süreç/PID yardımcıları var: `src-tauri/dpi-module/src/process.rs:15-27,56-69`.
- Önceki düzenleme ayrıntılı sürücü doğrulama hatasını koruyor ve dosya varlığını “driver yüklü” saymıyor.

Bu parçalar gerçek çalışma kanıtı değildir. `zapret2.rs:305-320`, `-status` argümanıyla başlatılan süreç 500 ms sonra hâlâ yaşıyorsa `calisiyor=true` ve `surucu_yuklu_mu=true` yazar. Bu durum motorun trafik işlediğini veya driver’ın yüklendiğini kanıtlamaz. `-install/-remove` yalnızca desteklenen parametre listesinde sayılır (`zapret2.rs:341-348`). Süreç stdout/stderr akışları `process.rs:15-27` içinde null’a yönlendirilmiştir.

## Bütünlük ve sürüm doğrulaması

Depoda pinlenmiş runtime sürümü, uygulama manifesti, beklenen SHA-256 listesi, Authenticode/publisher kontrolü, arşiv doğrulaması veya runtime updater bulunmadı. `validate_executable_exists` yalnız `Path::exists()` yapıyor (`src-tauri/dpi-module/src/validator.rs:20-33`). Lua kontrolleri de varlıkla sınırlı.

Upstream workflow executable’a sürüm/commit bilgisini ekliyor ve release paketleri için SHA-256 listesi üretiyor; uygulama bu verileri karşılaştırmıyor: [build sürüm bilgisi](https://github.com/bol-van/zapret2/blob/master/.github/workflows/build.yml#L2202-L2209), [release hash üretimi](https://github.com/bol-van/zapret2/blob/master/.github/workflows/build.yml#L2414-L2424). Hash, aynı yayın kanalından gelen eşlikçi dosyaya tek başına güven kökü sağlamaz.

## Güvenli kurulum mimarisi

1. Resmî repo/tag veya commit, lisans, Windows sürüm ve mimari matrisi sabitlensin; çalışma zamanında “latest” seçilmesin.
2. Uygulama sürüm kontrollü manifestinde release URL, dosya listesi, mimari, versiyon ve onaylı hash bulunsun. Varsa imza/publisher zinciri de doğrulansın.
3. Arşiv kullanıcı staging alanına alınsın. Boyut, mimari, beklenen dosyalar/hashler ve archive path traversal kontrol edilmeden çıkarılmasın veya çalıştırılmasın.
4. Doğrulanan içerik atomik olarak korumalı runtime dizinine kurulsun; önceki sürüm rollback için saklansın. Motor çalışırken değiştirme yapılmasın.
5. Her başlatmada manifest/hash/imza tekrar doğrulansın. Eksik, yanlış sürüm veya eşleşmeyen hash durumunda start başarısız olsun; fallback kullanılmasın.
6. Geri alma/temizlik yalnız manifestte kayıtlı ve uygulamanın sahip olduğu dosyalarla sınırlansın. Başka yazılıma ait driver servisi adına bakılarak durdurulmasın.
7. İndirme/kurulum ile driver değişikliği ayrı, açık kullanıcı onayı alsın; iptal ve rollback sonucu raporlansın.

Bu mimari öneridir; kurulum kodu/runtime eklenmedi.

## UAC ve driver yaşam döngüsü

- `IsUserAnAdmin` yalnız mevcut token’ı kontrol eder (`zapret2.rs:152-165`). UAC yükseltme/iptal akışı yok; command’in `admin_gerekli` boolean’ı çağırandan geliyor (`src-tauri/src/lib.rs:316-337`).
- Driver işlemi gerekçesi gösterilen dar kapsamlı elevated helper’a ayrılmalı; UAC iptali ayrı sonuç olmalı.
- Dosyanın mevcut olması, driver’ın kurulu/yüklü/aktif olması değildir. SCM durumu, driver sürümü/imzası, start sonucu ve motorun WinDivert handle’ı ayrı doğrulanmalı.
- Stop önce motorun kontrollü kapanmasını ve handle bırakmasını beklemeli. Yalnız bu uygulamanın sahip olduğu doğrulanmış driver kurulumu, üreticinin desteklediği yoldan kaldırılmalı.
- Ortak process helper `taskkill /F /T` ile yalnız PID’yi hedefliyor; process kimliği/handle sahipliği doğrulamıyor (`process.rs:29-49`). Bu yaşam döngüsü güvenli/eksiksiz sayılamaz.
- UAC reddi, Secure Boot/Code Integrity engeli, imza hatası, uyumsuz WinDivert, BFE durumu ve yarıda kesilen kurulum ayrı hata durumları olmalı. Windows korumaları kapatılmamalı.

## Son Windows kabul testleri — açık

- Windows 10/11’de temiz kurulum, update, kaldırma ve sonrasında servis/driver durumu.
- x64; destek iddia edilirse x86/ARM64. Yanlış mimari, eksik dosya, bozuk arşiv veya hash mismatch’te start’ın engellendiği.
- UAC accept/cancel, standart kullanıcı, yönetici token’ı, yönetilen policy, helper timeout.
- Secure Boot, Defender/EDR, VM, başka WinDivert sürümü ve BFE koşullarında doğru hata; sistem korumalarının değişmediği.
- Gerçek process/driver/handle ile durum eşleşmesi ve onaylanmış ağ test profili.
- Normal kapanış, crash, zorla kapanma, sign-out/reboot sonrasında process/servis temizliği.
- Path traversal, sürüm/hash/imza uyumsuzluğu, yarım indirme, disk dolması, update/rollback.

Gerçek Windows masaüstü testleri yapılmadı ve son kabul için açık. Bu tur otomatik testleri yeniden çalıştırmadım; kaynak, test, config, Registry, servis ve sistem ayarlarını değiştirmedim.
