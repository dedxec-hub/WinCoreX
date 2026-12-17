# WinCore X Lite — Aşama 7: GoodbyeDPI Entegrasyon İncelemesi

## Sonuç

**Mevcut entegrasyon iskelet düzeyinde; gerçek GoodbyeDPI runtime dosyaları ve motor uygulaması yok. Aşama 7 tamamlanmadı.** İnceleme salt okunurdur. Runtime indirilmedi, sürücü yüklenmedi, kaynak/test/config değiştirilmedi ve Windows ayarlarına dokunulmadı.

## Depodaki durum ve eksik bağımlılıklar

Kaynak ağacında build `target` çıktıları hariç GoodbyeDPI/WinDivert runtime EXE, DLL, SYS, CMD, manifest veya release archive bulunmadı. Tauri bundle kaynakları boş (`src-tauri/tauri.conf.json:38-55`).

Mevcut tanımlara göre eksikler:

1. `goodbyedpi.exe` — göreli varsayılan isim (`src-tauri/dpi-module/src/config.rs:11,55`).
2. `C:\Program Files\GoodbyeDPI\` hedef dizini (`config.rs:18,57`); depoda yok ve engine tarafından kullanılmıyor.
3. WinDivert runtime: x64 için beklenen `WinDivert.dll` + `WinDivert64.sys`, x86 için `WinDivert.dll` + `WinDivert32.sys`. Belirli release asset’ının kesin dosya listesi henüz seçilip doğrulanmamış.
4. Sürümle doğrulanmış başlatma profili ve gereken yardımcı dosyalar/scripts. Repo’da yok.

Resmî GoodbyeDPI README Windows 10/11 ve yönetici ayrıcalığı gereksinimini, release sayfası sürüm asset’larını açıklıyor: [README](https://github.com/ValdikSS/GoodbyeDPI), [releases](https://github.com/ValdikSS/GoodbyeDPI/releases). Uygulama bunlardan bir sürümü veya asset’ı pinlemiyor.

## Mevcut entegrasyonun hazır olduğu noktalar

- `MotorTipi::GoodbyeDPI` ve ortak durum/hata tipleri var (`src-tauri/dpi-module/src/dpi.rs:11-19,30-42,154-170`).
- Config’te `goodbyedpi.exe`, `C:\Program Files\GoodbyeDPI`, `--minimize`, `--no-pause` sabitleri bulunuyor (`config.rs:11-18,37-45,54-57`).
- `validate_goodbyedpi_executable` ve `validate_for_motor` yalnız executable varlığını sınar (`validator.rs:20-33,113-149`).
- Ortak trait `dpi.rs:319-344` içinde; fakat GoodbyeDPI implementasyonu/modülü yok. `dpi-module/src/lib.rs:11-31` yalnız Zapret2 modülünü dışa aktarır.
- Tauri AppState ve command yolu yalnız Zapret2’ı kullanır; başka motor tipi reddedilir (`src-tauri/src/lib.rs:17-23,73-76,310-351`). `src/lib/api.ts` ve React sayfalarında GoodbyeDPI invoke yolu yoktur.

## Bulgular

### G7-01 — Runtime ve bundle girdileri yok

**Severity: Blocker. Root cause/evidence:** EXE, WinDivert DLL/SYS ve çalışma dizini release asset’ına veya bundle resource’a bağlı değil (`config.rs:11-18,54-57`; `tauri.conf.json:38-55`). Generic validator sadece `Path::exists()` yapar (`validator.rs:20-33`).

**User impact:** Motor çalıştırılamaz; hazır/çalışıyor durumu gösterilirse yanlış olur.

**Recommended fix:** Release ve mimariyi sabitleyin, manifest/bütünlük doğrulaması ve güvenli staging tasarlayın. Doğrulanmış runtime olmadan motoru çalıştırılabilir göstermeyin.

**Potential side effects:** Paket boyutu/lisans yükümlülükleri ve Windows mimari matrisi artar.

### G7-02 — Engine ve frontend-to-Rust yolu yok

**Severity: Blocker. Root cause/evidence:** Ortak trait/validator uygulanabilir GoodbyeDPI özelliğine bağlanmamış. Yalnız Zapret2 modülü var (`dpi-module/src/lib.rs:11-31)); Tauri state/commands GoodbyeDPI’ı reddediyor (`src-tauri/src/lib.rs:17-23,310-351)); frontend wrapper/page yok.

**User impact:** Kullanıcı başlatamaz, durduramaz ve durumu göremez.

**Recommended fix:** Runtime/driver sözleşmesi doğrulandıktan sonra motor state, gerçek process+driver durumu, kontrollü lifecycle, hata modeli ve invoke/UI yolu eklenmeli.

**Potential side effects:** Birden fazla motor ve ortak WinDivert için çakışma/sahiplik yönetimi gerekir.

### G7-03 — Sürüm/bütünlük denetimi ve doğrulanmış argüman profili yok

**Severity: High. Root cause/evidence:** Validator varlık dışında hash, imza/publisher, sürüm, arşiv veya DLL/SYS uyumu denetlemiyor (`validator.rs:20-33)). `--minimize`/`--no-pause` sabitleri profile bağlanmamış (`config.rs:37-45`).

**User impact:** Değiştirilmiş/uyumsuz executable basit varlık kontrolünü geçebilir; argüman davranışı kanıtlanmamıştır.

**Recommended fix:** Pinlenmiş release, mimari bazlı manifest, hash/imza doğrulaması, arşiv path koruması, atomik staging/rollback ve start öncesi yeniden doğrulama.

**Potential side effects:** Her release manifest güncellemesi ve uygulama yayını gerektirir; upstream imza durumu için açık güven kararı gerekir.

### G7-04 — UAC ve sürücü/process yaşam döngüsü yok

**Severity: High. Root cause/evidence:** GoodbyeDPI admin/UAC helper’ı yok. Ortak process helper PID döndürür ve stop’ta `taskkill /F /T` çağırır; child handle, SCM state, WinDivert handle cleanup ve sahiplik kontrolü yok (`process.rs:15-49`). README yönetici gereksinimini belirtir ([GoodbyeDPI README](https://github.com/ValdikSS/GoodbyeDPI)).

**User impact:** Başlatma yetkisiz kalabilir; zorla kapatma sürücü/handle cleanup’ını garanti etmez.

**Recommended fix:** Onaylı ve dar kapsamlı elevation, iptalin ayrı sonucu, process handle ile kontrollü stop ve yalnız doğrulanmış uygulama-owned driver cleanup.

**Potential side effects:** UAC gecikmesi/iptali, reboot gerekmesi ve diğer WinDivert kullanan uygulamalarla çakışmalar.

## Güvenli kurulum ve kabul testleri

Aşama 6 hazırlık raporundaki pinlenmiş release, manifest/hash/imza, staging, path traversal koruması, atomik kurulum ve rollback modeli uygulanmalı. GoodbyeDPI ile Zapret2 ortak WinDivert runtime/servis kullanacaksa sürüm ve SCM çakışması çözülmeli. Driver signature, Secure Boot, Defender veya Code Integrity kapatılmamalı.

Gerçek Windows kabulinde:

- Windows 10/11 install/uninstall; x64 ve destek iddiası varsa x86/ARM64 seçimi.
- Release dosya listesi, hash/imza/publisher mismatch, bozuk/eksik arşiv, yanlış mimari, update ve rollback.
- UAC kabul/red, standart kullanıcı ve yönetici token’ı, Secure Boot, Defender/EDR ve driver policy.
- Başka WinDivert kullanan uygulama varken başlat/durdur; SCM driver sürüm/sahiplik kontrolü.
- Normal kapanış, UI exit, crash, zorla kapatma ve reboot sonrası process/handle/service.
- Doğrulanmış profil ile ağ filtre işlevi ve hata halinde sistem/ağ durumunun kontrollü doğrulanması.

Bu testler yapılmadı. Aşama 7 gerçek çalışma doğrulaması açık; otomatik test bu turda çalıştırılmadı ve kaynak değişikliği yapılmadı.
