# WinCore X — Kritik Sorunlar Teknik Analizi

**İnceleme:** Salt okunur kaynak analizi ve uygulama planı  
**Sonuç:** Global kilidin uygulama içi kapsamı kaynakta doğrulandı. GoodbyeDPI entegrasyonunun eksikliği ve Zapret2 başlatma kusurları kaynakta doğrulandı. Defender taraması ve gerçek Windows driver durumu bu checkout’tan doğrulanamadı.  
**Değişiklik:** Yalnız bu rapor oluşturuldu. Kaynak, test, konfigürasyon, kullanıcı değişiklikleri, bağımlılıklar veya Git durumu değiştirilmedi.

## Yönetici özeti

- AppState içindeki tek operation mutex’i dört farklı Tauri komutunda kullanılıyor. Temizlik komutu bu kilidi uzun PowerShell işlemi boyunca tuttuğu için RAM temizliği ve ayar/Registry yazımı gibi bağımsız komutlar da anında busy alabiliyor.
- Uygulamada Defender taraması başlatan command, frontend API veya UI yolu bulunamadı. Harici Defender taramasının bu mutex’i tuttuğu iddia edilemez. Bu spesifik çakışmanın uygulama kaynaklı nedeni kanıtlanamadı.
- GoodbyeDPI için yalnız enum/config/validator iskeleti var; motor implementasyonu, AppState nesnesi, Tauri command bağlantısı ve frontend invoke yolu yok. Başlatılamamasının kaynakta kanıtlanan temel sebebi özellik entegrasyonunun bulunmaması.
- Zapret2 komutları backend’e kayıtlı, fakat frontend’den invoke yolu yok. Ayrıca varsayılan runtime dosyaları yok, exe adı upstream artifact adıyla uyuşmuyor ve başlatma kodu status sorgusunu uzun yaşayan motor gibi ele alıyor.

## 1. Global işlem kilidi

### G1 — Global mutex bağımsız işlemleri birbirine bağlıyor

**Severity: Critical**

**Kök neden:** src-tauri/src/lib.rs:19-29 içinde AppState.operation tek Mutex<()> olarak tanımlı. begin() try_lock kullanıyor ve kilit alınamazsa aynı genel ApiError::busy() hatasını döndürüyor. Bekleme kuyruğu veya kaynak/iş türü ayrımı yok.

**Kilit alan frontend-to-Rust yolları:**

| İşlem | Frontend yolu | Backend yolu |
|---|---|---|
| RAM temizliği | src/lib/api.ts:42 → src/pages/MemoryPage.tsx:43-66 | src-tauri/src/lib.rs:194-199 |
| Dosya/cache temizliği | api.ts:45-59 → src/pages/CleanupPage.tsx:63-123 | lib.rs:222-234 → cleanup::perform |
| Startup Registry girdisi | api.ts:60-63 → src/pages/StartupPage.tsx:35-58 | lib.rs:211-220 |
| Tercih kaydı | api.ts:44-46 → src/pages/SettingsPage.tsx | lib.rs:246-255 |

RAM temizliği lib.rs:194-199’da, dosya temizliği lib.rs:222-234’te aynı begin() çağrısını kullanır. Cleanup çağrısı guard kapsamındayken cleanup.rs:561’de PowerShell scriptini 900 saniyeye kadar bekleyebilir. Bu sırada clean_memory begin() içinde beklemez; try_lock başarısız olur ve lib.rs:27-29 nedeniyle busy döner. Başlangıç ayarı ve tercih kaydı da aynı şekilde etkilenir.

Dashboard/sistem bilgisi okuma, cleanup önizlemesi ve DPI status/start/stop bu global kilidi almıyor (lib.rs:185-192,236-239,310-363). Dolayısıyla kilit tüm backend işlemlerini koordine etmiyor; yalnız dört komutu gereksiz yere birbirine bağlıyor.

**Kullanıcı etkisi:** Uzun cleanup süresince RAM temizliği, ayar ve başlangıç uygulaması değişiklikleri başlatılamayabilir. Busy mesajı hangi işlem/kaynağın çakıştığını belirtmez.

**Önerilen çözüm:** Global mutex yerine kaynak bazlı koordinatör kullanın. RAM temizliği ve dosya temizliği paralel çalışmalı. Aynı dosya/cleanup kaynağını değiştiren işler, cleanup ile rollback/restore ve aynı Windows servislerini yöneten işler seri tutulmalı. StartupRegistry ve Preferences kendi aralarında seri kalmalı; diğer işlerden bağımsız olmalı. Birden çok kaynak alan işler kilitleri sabit sırada almalı. Çakışma olursa busy yanıtı ilgili kaynak/aktif işi belirtmeli.

**Olası yan etkiler:** RAM ve disk işleri birlikte CPU/disk baskısını yükseltebilir. Kaynak anahtarları eksik tanımlanırsa dosya veya servis yarışları yaşanabilir.

### G2 — Frontend işlem durumu sayfa bazlı; task/progress/cancel API’si yok

**Severity: High**

CleanupPage kendi isChecking/isCleaning/error state’ini tutar (CleanupPage.tsx:27-33,74-123). MemoryPage de ayrı state kullanır (MemoryPage.tsx:22-26,53-66). App.tsx:39-69 yalnız aktif sayfayı render ediyor; sayfalar arasında yaşayan task store’u bulunamadı. api.ts:42-59 komutları doğrudan invoke edip sonuç Promise’ı bekliyor.

Cleanup backend’i işlem sonunda özet ve sayaç döndürür (cleanup.rs:508-514,561-580); başlangıçtan sona task id/event/progress yok. RAM command’i de tek sonuç döndürür (lib.rs:194-199). Kullanıcı iptal komutu yok. powershell.rs:301-320 içindeki timeout child’ı otomatik sonlandırır; bu kullanıcı kontrollü cancellation değildir. Cleanup hata kolunda backup varsa restore denenir (cleanup.rs:545-566), ancak bu bir task cancellation modeli değildir.

**Kullanıcı etkisi:** İş devam ederken başka sayfaya geçince ortak durum görünmez; uzun temizlikte aşama, ilerleme, hata ve iptal imkânı yoktur.

**Önerilen çözüm ve API taslağı:** Backend’de task registry; typed task snapshot: id, kind, status, phase, gerçek sayaç varsa progress, zamanlar, hata ve sonuç/kısmi sonuç. Tauri komutları start_operation, get_operations, cancel_operation ve task durum event’i. React ortak provider/store bu durumu navigasyon boyunca korusun. Yüzde yalnız gerçek sayaçlardan üretilsin; aksi durumda aşama metni gösterilsin. İptal cleanup öğe sınırlarında kooperatif olsun ve kısmi sonucu açıklasın. RAM çalışma kümesi çağrısı başladıktan sonra iptal edilemez durumunu bildirsin; zorla process sonlandırma eklenmesin.

**Olası yan etkiler:** Task geçmişi için saklama sınırı gerekir. Cancellation sonrası geri alınamayan dosyalar veya kısmi sonuçlar kullanıcıya açıkça gösterilmelidir.

### G3 — Windows Defender hızlı taraması kaynakta yok

**Severity: Not reproducible from this checkout / runtime cause unverified**

Repo içinde Start-MpScan, MpCmdRun veya Defender quick scan başlatan bir invoke/command/UI yolu bulunamadı. Defender ifadesi geçen bazı satırlar başka işlemlerdir: powershell.rs:342-344 hata sınıflandırması; storage.rs:53,65 korumalı startup girdisi; storage.rs:347,390,677 rollback türü.

**Sonuç:** Uygulama içindeki bir taramanın global mutex’i tuttuğu gösterilemiyor. Defender taraması Windows Security veya başka bir uygulamadan başlatılıyorsa bu uygulamanın AppState.operation mutex’ini alamaz. Gözlenen RAM başlatma engeli app içinde cleanup gibi başka bir mutex tüketicisi, işletim sistemi kaynak baskısı veya bu checkout dışındaki kod kaynaklı olabilir; mevcut kanıt bunlar arasında karar vermez.

**Önerilen çözüm:** Uygulama özelliği olarak Defender taraması varmış gibi raporlamayın. Windows masaüstü kabulinde harici Defender taraması açıkken RAM ve cleanup komutlarını deneyip uygulama busy yanıtı ile OS kaynak gecikmesini ayırın.

## 2. GoodbyeDPI ve Zapret ayrı incelemesi

Kaynak envanterinde derleme target klasörleri hariç runtime EXE/DLL/SYS ve ilgili arşiv/profil dosyaları bulunmadı. src-tauri/tauri.conf.json:38-55 bundle resources alanı boş. Bu analiz, çalışan Windows kurulumunda sistem dizinleri veya SCM servisleri bulunduğunu/yokluğunu iddia etmez.

### D1 — GoodbyeDPI özelliği çalıştırılabilir şekilde entegre edilmemiş

**Severity: Blocker**

**Kök neden:** GoodbyeDPI motoru ve frontend/backend command zinciri yok.

**Kaynak kanıtı:**

- Enum/config sabitleri mevcut: src-tauri/dpi-module/src/dpi.rs:11-19; config.rs:11-19,37-57.
- Validator sadece executable Path::exists() kontrolü yapar: validator.rs:30-43,113-149.
- Modül yalnız zapret2 motorunu dışa aktarır; GoodbyeDPI implementasyonu yok: dpi-module/src/lib.rs:11-31.
- AppState yalnız Zapret2Motor taşır: src-tauri/src/lib.rs:17-23,72-76. DPI command’leri yalnız Zapret2 kabul eder ve diğer motor tipini unsupported döndürür: lib.rs:310-363.
- src/lib/api.ts:1-80 içinde DPI invoke wrapper’ı, frontend sayfalarında GoodbyeDPI start/stop yolu yok.

**Gerekli dosyalar:** Config’te göreli goodbyedpi.exe adı ve Program Files dizini sabiti bulunur (config.rs:11-19,54-57); fakat bunlar paketlenmiş değildir ve install/current-directory yolu belirlenmemiştir. WinDivert runtime ve doğru mimari sürücüsü de gerekir. Belirli upstream release veya dosya listesi pinlenmemiştir. Bu nedenle hangi dosyanın makinede bulunduğu hakkında kesin runtime iddiası yoktur.

**UAC/driver:** GoodbyeDPI motor command’i olmadığından ona özel UAC/driver kontrol veya lifecycle yok. powershell.rs:133-163,165-263 içindeki genel elevated PowerShell helper’ı GoodbyeDPI yoluna bağlı değildir.

**Hata/log:** Başlatma hata yüzeyi yoktur. DPI logger sadece bellekte 1000 kayıt tutar (dpi-module/src/logger.rs:1-35,57-74); Tauri log okuma command’i veya UI yok. Gerçek GoodbyeDPI/Windows event logu sağlanmadı.

**Kullanıcı etkisi:** UI’dan başlatma mümkün değil; config sabitleri özelliğin hazır olduğunu göstermez.

**Önerilen çözüm:** Sonraki geliştirmede pinlenmiş resmi runtime ve mimari belirleyin; mutlak resource/current directory, doğrulanmış parametre profili, engine/state, UAC sonucu, WinDivert state/SCM, kontrollü process lifecycle, structured hata/log ve frontend invoke yolunu birlikte tasarlayın. Güvenlik doğrulamalarını zayıflatmayın.

**Olası yan etkiler:** Installer boyutu/lisans yükümlülükleri artar; Zapret ile ortak WinDivert sürüm/SCM çakışması yönetilmelidir.

### D2 — Zapret2 frontend’e bağlı değil ve backend false-positive durum üretebilir

**Severity: Blocker for UI start; Critical for reported runtime state**

**Kök neden:** Tauri command kayıtları var ama React invoke yolu yok. Ayrıca start implementation yanlış argüman ve yetersiz başarı sinyali kullanıyor.

**Frontend-to-Rust kanıtı:** Handler get_dpi_motor_status, dpi_motor_baslat, dpi_motor_durdur, dpi_parametreler’i kaydeder (src-tauri/src/lib.rs:161-179). Backend bunları AppState Zapret2 motoruna yönlendirir (lib.rs:310-363). Frontend api.ts:1-80 içinde karşılık gelen invoke bulunmuyor.

**Executable/yol/bağımlılık kanıtı:**

- Varsayılan executable zapret.exe, driver dizini \\Program Files\\WinCore X\\xecdi: src-tauri/dpi-module/src/config.rs:9-18,51-63.
- Process runner Command::new ile verilen adı başlatır, current_dir ayarlamaz: dpi-module/src/process.rs:11-27. Göreli executable çalışma dizinine bağımlıdır.
- Executable validator yalnız dosya varlığı kontrolüdür: validator.rs:30-43,99-111.
- Zapret doğrulayıcı driver klasörü ve zapret-lib.lua, lua/in.lua, lua/out.lua dosyalarını arar: zapret2.rs:19-20,65-142. WinDivert DLL/SYS ve SCM driver state kontrol etmez.
- Bu runtime dosyaları source tree’de yoktur; bundle resource alanı boştur. Önceki Aşama 6 hazırlık raporu upstream workflow’un winws2.exe ve mimariye özgü WinDivert dosyaları kullandığını belgelemiştir; mevcut zapret.exe varsayılanıyla isim uyumsuzluğu vardır.

**Başlatma parametresi ve durum kanıtı:**

- ZAPRET_STATUS_ARG değeri -status: config.rs:28-35.
- baslat() executable’ı -status ile başlatır ve 500 ms sonra PID hâlâ yaşıyorsa basarili_baslat(pid, true) çağırır: zapret2.rs:256-268,300-329.
- -install/-remove yalnız desteklenen argüman listesinde gösterilir, bu start yolunda kullanılmaz: zapret2.rs:341-348.

PID’nin yaşaması trafik motorunun çalıştığını veya driver’ın yüklendiğini kanıtlamaz. SCM/WinDivert state sorgusu yoktur; gerçek Windows driver durumu bu kaynak incelemesinde bilinmiyor.

**UAC:** admin_gerekli true olduğunda IsUserAnAdmin kontrol ediliyor (zapret2.rs:152-165,300-303), fakat DPI başlatma command’i UAC yükseltme/cancel yolunu çağırmıyor. admin_gerekli frontend/caller’dan boolean olarak geliyor (lib.rs:316-337); gereken ayrıcalık kararı backend runtime gereksiniminden türetilmelidir.

**Hata/log:** process.rs:15-27 child stdout/stderr’ı null’a yönlendiriyor. DpiLogger bellekte sınırlı ve Tauri üzerinden okunmuyor. Runtime stderr, gerçek app logu veya driver event logu mevcut değil; bu yüzden runtime arızasının hangi OS hatası olduğu doğrulanmadı.

**Stop:** process.rs:29-49 taskkill /PID /F /T kullanır; Child handle, executable kimliği veya driver cleanup doğrulaması yok. Bu davranış kontrollü motor/driver kapanışını kanıtlamaz.

**Kullanıcı etkisi:** UI yoluyla start çağrısı yok. Elle/backend çağrısı olsa da yanlış executable/working directory, eksik dependency veya -status nedeniyle hata/yanlış başarı durumu olası değil, kaynakta doğrudan görülen kusurlardır. Gerçek Windows’ta hangisinin kullanıcı ekranındaki ilk hata olduğu runtime testi olmadan söylenemez.

**Önerilen çözüm:** Runtime ve release sabitlenmeden motoru kullanılabilir göstermeyin. Mutlak bundle/resource yolu ve çalışma dizini, runtime hash/imza/sürüm doğrulaması, doğrulanmış CLI profili, driver/process state ayrımı ve gerçek exit/handle sonucu kullanın. UAC cancel ayrı hata olsun. Process handle üzerinden kontrollü stop; sonra structured log/error ve frontend invoke/UI. WinDivert servisini sadece uygulamaya ait olduğu doğrulanırsa yönetin.

**Olası yan etkiler:** Upstream sürüm/CLI güncellemeleri parametre profili ve paket matrisini etkiler; süreç/driver lifecycle Windows 10/11 gerçek cihazlarında ayrıca doğrulanmalıdır.

## İstenen hedef mimari için uygulama adımları

### İşlem yönetimi

1. Global AppState.operation yerine kaynak anahtarlı OperationManager ekleyin: MemoryTrim, CleanupFilesystem, CleanupWindowsServices, StartupRegistry, Preferences; gelecekte DPI için WinDivertDriver.
2. RAM ile dosya cleanup paralel çalışsın. Aynı filesystem cleanup, rollback/restore veya ortak service kaynaklarına dokunan işler seri olsun. Birden çok resource alan işler lock’ları sabit sırayla alsın; bağımsız kaynaklar genel busy almamalı.
3. Uzun işler için typed task snapshot ve id üretin. Önerilen Tauri arayüzü start_operation, get_operations, cancel_operation ve task event yayınıdır. React ortak provider/store navigasyon boyunca task durumunu korusun; her işin state/progress/error/cancel kontrolü ayrı olsun.
4. Progress gerçek backend sayacı varsa yüzde olsun; değilse phase/state metni gösterin. Tahmini yüzde kullanmayın.
5. İptal cleanup öğe sınırlarında kooperatif olsun; tek öğenin move/delete/restore bütünlüğü korunsun. Kısmi sonuç, kalan dosya ve rollback/backup durumu gösterilsin. RAM native çağrısı başladıktan sonra zorla kesilmesin; UI iptalin desteklenmediğini belirtmeli.
6. Aynı kaynaktaki yeni çağrı conflict ederse genel değil kaynak/aktif iş adıyla cevap verin. Tamamlanmış task geçmişini sınırlı tutun.

### GoodbyeDPI/Zapret2

1. Desteklenen resmi upstream sürüm, lisans, mimari, minimum Windows build ve WinDivert sürümünü belirleyin; uygulama sürümlü manifestte sabitleyin.
2. Runtime için asset listesi, architecture, SHA-256 ve varsa Authenticode publisher/signature doğrulaması ekleyin. Arşiv path traversal kontrolü, staging, atomic kurulum ve rollback olmadan dosyaları çalıştırmayın. Hash mismatch fail-closed olmalı.
3. Engine path/current_dir ve parametre profilini seçilen upstream sürümle doğrulayın. GoodbyeDPI için engine ve invoke/UI; Zapret için mevcut backend yolunun gerçek başlatma/status davranışını düzeltin.
4. Backend engine gereken yetkiyi belirlesin; kullanıcı onaylı dar UAC helper, cancel/error ayrımı, WinDivert SCM/handle state ve motor process state’ini ayrı takip etsin.
5. Başlatma/stop sahip olunan child/process handle ile yönetilsin. Driver yalnız bu uygulama kurulumuna ait olduğu sürüm/sahiplik ile doğrulanırsa durdurulup kaldırılsın.
6. Structured hata/logları task manager ve frontend’e iletin. Süreç stdout/stderr tanılama verisi güvenli biçimde yakalansın; gerçek çalışma/driver başarı durumu yalnız doğrulanmış state’ten türesin.

## Test ve kabul senaryoları

### Otomatik testler

- RAM cleanup + filesystem cleanup birlikte başlatıldığında ikisi de çalışır; aynı filesystem cleanup çakışır ve doğru resource conflict verir.
- Registry/preferences, cleanup ve RAM işleri bağımsız kaynaklardayken engellenmez; hata veya panic sonrası kilit bırakılır.
- Çoklu kaynak kilit sırası deadlock üretmez; cleanup/rollback aynı hedefte yarışmaz.
- Task id/state transitions, ayrı hata izolasyonu, progress sayaçları ve sayaç yokken phase görünümü.
- Cleanup öğeleri arasında iptal, kısmi başarı/backup/restore raporu; irreversible item etkisinin açık raporu.
- UI’da sayfa değişimi, birden çok eşzamanlı task, çift tıklama, progress/event cleanup ve task tamamlandı/hata durumları.
- DPI runtime eksik/yanlış mimari/hash mismatch/profile invalid olduğunda start fail-closed; erken exit, UAC cancel, driver state error, kontrollü stop ve hata logu.
- Mevcut tüm testleri koruyup değişiklik sonrası npm build ve Rust unit/integration suite’lerini çalıştırın; test silme/atlama yok.

### Gerçek Windows masaüstü kabulü

- Windows 10/11’de RAM ve filesystem cleanup paralelliği, aynı hedef cleanup çakışması, rollback ve Windows Update/BITS servis etkileşimi.
- Harici Defender Quick Scan sürerken app RAM/dosya cleanup çağrıları. Uygulama kaynaklı busy ile OS CPU/disk gecikmesini ayrı kaydedin.
- UI route değişimleri sırasında görev durumu, hata, cancel ve app exit davranışı.
- Pinlenmiş gerçek GoodbyeDPI/Zapret paketlerinde mimari, working directory, CLI profile, UAC accept/cancel, WinDivert/SCM/handle ve process state.
- Normal stop, crash, zorla kapatma, reboot; Defender/EDR, Secure Boot, yönetilen policy, VM ve diğer WinDivert kullanan uygulamalar. Güvenlik kontrolleri kapatılmamalı.

Bu çalışma sırasında gerçek Windows masaüstü veya runtime testi yapılmadı. Çalışan makinenin Defender tarama durumu, SCM bilgisi ve runtime logları kanıt olarak mevcut değil. Bu nedenle rapor bu durumlar için tahmin sunmaz.
