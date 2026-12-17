# WinCore X Lite - Aşama 4: Pencere, Tepsi ve Ekran Uyumu

Tarih: 2026-12-12

## Durum

Kaynak ve otomatik kontroller başarılı. Gerçek Windows arayüzünde etkileşim doğrulaması yapılamadı; pencere ve tepsi davranışları masaüstünde manuel olarak teyit edilmelidir.

## Yapılan işler

- Tauri yerleşik tepsi API'si etkinleştirildi. Tepsi menüsünde Göster, Gizle ve Çıkış eylemleri var. Sol tıklama pencereyi açıp kapatıyor; tepsi nesnesi uygulama ömrü boyunca yönetilen durumda tutuluyor. Kaynak: [lib.rs](../src-tauri/src/lib.rs:14), [lib.rs](../src-tauri/src/lib.rs:94).
- Başlangıç konumu aktif ekranın çalışma alanı ve pencere boyutu kullanılarak fiziksel koordinatlarla hesaplanıyor; taşmayı önlemek için boyutlar sınırlandırılıyor. Kaynak: [lib.rs](../src-tauri/src/lib.rs:36).
- Tek örnek başlatma mevcut pencereyi gösterip odaklıyor. --autostart ve minimize_to_tray etkinse başlangıç penceresi gizleniyor. Kaynak: [lib.rs](../src-tauri/src/lib.rs:59), [lib.rs](../src-tauri/src/lib.rs:88).
- minimize_to_tray açıkken küçültme pencereyi gizliyor. Kapatma tercihi açıksa X uygulamayı sonlandırıyor; değilse pencere gizleniyor. Tepsi menüsündeki Çıkış app.exit(0) çağırıyor. Kaynak: [lib.rs](../src-tauri/src/lib.rs:130).
- Özel başlık çubuğunda sürükleme alanı ve X düğmesinde no-drag işareti var. Frontend X window_close komutunu çağırıyor; Rust uygulamayı sonlandırıyor. Kaynak: [TitleBar.tsx](../src/components/TitleBar.tsx:11), [TitleBar.tsx](../src/components/TitleBar.tsx:23), [lib.rs](../src-tauri/src/lib.rs:161), [lib.rs](../src-tauri/src/lib.rs:256).

## Doğrulama

- npm run build: başarılı.
- cargo check --manifest-path src-tauri/Cargo.toml: başarılı. Mevcut kullanılmayan kod uyarıları sürüyor.
- cargo test --manifest-path src-tauri/Cargo.toml -q: 42 birim + 24 entegrasyon testi geçti.
- cargo test --manifest-path src-tauri/dpi-module/Cargo.toml -q: 56 test geçti.
- cargo fmt --manifest-path src-tauri/Cargo.toml -- --check: başarılı.
- Gerçek Windows GUI otomasyonu pencere oluşturamadı/zaman aşımına uğradı. Tray, X, minimize, monitör değişimi ve yüksek DPI davranışları fiziksel Windows arayüzünde doğrulanmadı.

## Sınırlar ve takip

- Başlangıç konumlandırması ve taşma sınırlandırması kaynakta mevcut; başka monitöre sürükleme ve DPI değişimi gerçek GUI'de denenmedi.
- Tepsi menüsü ve sol tıklama/toggle akışı kaynakta bağlı; işletim sistemi tepsisinde olay teslimi doğrulanmadı.
- X komutu app.exit(0) çağırıyor; süreç kapanışının OS seviyesinde gözlemi yapılamadı.
- Test derlemelerinde unused import/dead code uyarıları görüldü; testleri etkilemedi.

## Sonuç

Aşama 4 kaynak ve otomatik test düzeyinde tamamlandı. Windows GUI testi yapılamadığı için masaüstü kabul doğrulaması açık kalıyor.
