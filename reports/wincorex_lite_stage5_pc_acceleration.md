# WinCore X Lite — Aşama 5: PC Hızlandırma Modülü

## Durum

**PASS — kaynak ve otomatik doğrulama.** Gerçek masaüstü kabul kontrolleri yapılmadı ve son kabul aşamasına açık bırakıldı.

## İnceleme ve tamamlananlar

- Temizlik arayüzü artık işlemden önce backend dry-run önizlemesini alıyor; seçili alanları, tahmini dosya/adet/boyutu ve kullanımda olan dosya sayısını onay penceresinde gösteriyor. Geri Dönüşüm Kutusu seçilirse kalıcı silme için ikinci, açık onay istiyor. Yedekleme ile bu geri döndürülemez işlemin birlikte seçilmesi reddediliyor. Kaynak: `src/pages/CleanupPage.tsx:63-109`, `src-tauri/src/cleanup.rs:508-532`.
- Başlangıç uygulaması ekranı eklendi. Yalnızca mevcut Windows kullanıcısının HKCU Run girdilerini listeler; yalnızca REG_SZ ve REG_EXPAND_SZ türlerini değiştirebilir. Windows bileşenlerinin ad/yol örüntüleri ve WinCore X Lite girdisi korunur. Devre dışı bırakma önce aynı Registry türü/verisini uygulamanın yedek anahtarına yazar, sonra asıl değeri siler; kayıt buradan geri yüklenebilir. Her değişiklikten önce onay alınır. Kaynak: `src/pages/StartupPage.tsx`, `src-tauri/src/storage.rs:45-190`, `src-tauri/src/lib.rs:207-219`.
- Otomatik başlatma Registry yazma hatası artık yutulmuyor. Tercihler belleğe ancak dosya ve Registry yazımı başarılı olunca işleniyor; Registry yazımı başarısızsa önceki tercih dosyası geri yazılıyor. Ayarlar arayüzü hata mesajını gösteriyor. Kaynak: `src-tauri/src/storage.rs:525-573`, `src/pages/SettingsPage.tsx:39-52`.
- Dashboard’a CPU kullanımı eklendi. CPU, Windows sistem zamanı farklarıyla ölçülür; RAM GlobalMemoryStatusEx/PerformanceInfo ile, disk kapasitesi GetDiskFreeSpaceEx ile okunur. Dashboard 5 saniyede bir yenilenir; disk ölçümü 12 saniye önbelleklenir. Bellek ekranının 4 saniyelik polling’i yalnızca gerçek zamanlı seçenek açıkken çalışır. Kaynak: `src-tauri/src/system.rs:64-85,132-160,252-324`, `src/components/SystemDashboard.tsx:101-135`, `src/pages/MemoryPage.tsx:16,68-73`.
- Bellek temizleme süreci sonlandırmaz; erişilebilen süreçlerin çalışma kümelerini EmptyWorkingSet ile daraltır. İşlem öncesi onayda uygulamaların belleğe yeniden erişirken kısa süre yavaşlayabileceği açıklanır. Kaynak: `src-tauri/src/system.rs:656-704`, `src/pages/MemoryPage.tsx:43-63`.
- Windows Update önbelleği temizliği sadece daha önce çalışıyor olan wuauserv ve BITS hizmetlerini durdurup yeniden başlatmayı dener. Stop/restart hataları artık CleanupResult uyarısı olarak React ekranına taşınıyor. Kaynak: `src-tauri/src/cleanup.rs:276-292,335,593-655`, `src/pages/CleanupPage.tsx:248-252`.

## Testler

- `npm run build`: geçti (1673 modül).
- `cargo check --manifest-path src-tauri/Cargo.toml`: geçti.
- `cargo test --manifest-path src-tauri/Cargo.toml -q`: 44 birim ve 24 entegrasyon testi geçti.
- `cargo test --manifest-path src-tauri/dpi-module/Cargo.toml -q`: 56 test geçti.
- `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`: geçti.
- package.json içinde ayrı npm test/lint komutu bulunmuyor.

## Kapsam ve açık kabul kontrolleri

- Başlangıç uygulaması yönetimi yalnızca geçerli kullanıcının HKCU Run kayıtlarını kapsar. HKLM Run, Startup klasörü, görev zamanlayıcı ve çalışan arka plan süreçleri bu ekrandan yönetilmez.
- Bellek ölçümü ve temizliği, başlangıç uygulaması Registry yazma/geri alma, temp dosya temizliği ve hizmet yeniden başlatma uyarıları gerçek Windows masaüstünde denenmedi. UAC istemi veya canlı sistem ayarı değiştirilmedi.
- Başlangıç koruması isim ve dosya yolu örüntülerine dayanır. Masaüstü kabulünde farklı Windows 10/11 kurulumlarında koruma kapsamı ve kayıt geri yükleme doğrulanmalıdır.
- Temp/cache silme kapsamı önizlenip kullanıcı tarafından onaylanır; yedekleme seçeneği etkinse seçilen dosyalar karantinaya taşınır. Geri Dönüşüm Kutusu kalıcı silinir ve yedeklenemez.

## Sonuç

Aşama 5 kod ve otomatik test düzeyinde tamamlandı. Gerçek Windows masaüstü testleri final kabul için açık.