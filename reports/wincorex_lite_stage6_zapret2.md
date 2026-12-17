# WinCore X Lite — Aşama 6: Zapret2 Entegrasyonu

## Durum

**BLOCKED — aşama tamamlanmadı.** Kaynak ve test incelemesi yapıldı, hatalı genel sürücü doğrulama hatası ayrıntılı hale getirildi ve dosyaların var olması sürücünün yüklü olduğuna kanıt sayılmıyor. Tam çalışır Zapret2/WinDivert entegrasyonu için gerekli runtime dosyaları ve başlatma profili depoda bulunmuyor. Sürücü yüklemesi, UAC, ağ yönlendirmesi veya gerçek Windows sürücü testi yapılmadı.

## Bulgular

### A6-01 — Çalıştırılabilir motor ve WinDivert dosyaları pakette yok

**Severity: Blocker.** DpiConfig varsayılanı zapret.exe ve C:\Program Files\WinCore X\xecdi yolunu kullanıyor (src-tauri/dpi-module/src/config.rs:10-16,54-56). Bundle kaynakları boş (src-tauri/tauri.conf.json:55) ve kaynak ağacında Zapret/WinDivert runtime dosyaları yok. Upstream Zapret2 Windows build workflow'u winws2.exe ile WinDivert DLL/SYS dosyalarını üretip paketliyor ([upstream Windows build](https://github.com/bol-van/zapret2/blob/master/.github/workflows/build.yml)).

**Root cause / evidence:** Uygulama Tauri resource path belirlemiyor; executable varsayılanı göreli zapret.exe. Kaynakta WinDivert .sys/.dll yok, gerçek motor konfigürasyonu/strateji argümanı da ayarlanmıyor.

**User impact:** Kurulumda motorun bulunması garanti değil. Varsayılan çalışma dizininden bağımsız biçimde motor bulunamaz veya yanlış executable aranmaya çalışılır; özellik kullanıcıya sunulabilecek durumda değil.

**Recommended fix:** Onaylı ve sürüm sabitlenmiş upstream Windows runtime paketini projeye ekleyip Tauri resource olarak kurulum/portable paketlerine dahil edin. Tam kaynak yolu resource_dir üzerinden türetilsin; kullanıcı profili/argümanlar yalnızca desteklenen yapılandırmadan gelsin. İmza/lisans ve paket bütünlüğü doğrulamaları Aşama 10 kapsamında ayrıca incelensin.

**Potential side effect:** Büyük runtime dosyaları installer/portable boyutunu artırır; mimari ve sürücü imza desteği Windows build matrisine bağlı olur.

### A6-02 — Başlatma komutu motor başlatmıyor ve başarı durumunu yanlış işaretleyebilir

**Severity: Critical.** Zapret2Motor::baslat executable'ı -status ile başlatıyor (src-tauri/dpi-module/src/zapret2.rs:306-327) ve süreç 500 ms sonra hâlâ çalışıyorsa surucu_yuklu_mu = true döndürüyor (:312). -install ve -remove sabitleri yalnızca desteklenen argüman listesinde; yükleme/kaldırma akışında çağrılmıyor (src-tauri/dpi-module/src/zapret2.rs:340-348).

**Root cause / evidence:** Tek baslat akışı bir durum sorgusunu uzun ömürlü motor süreci gibi ele alıyor. WinDivert hizmet durumu veya driver load sonucunu sorgulayan yol yok.

**User impact:** Uygulama çalışan motor veya yüklü sürücü varmış gibi yanlış durum bildirebilir; başlangıç ve durdurma kullanıcıya beklenen ağ işlevini sağlamaz.

**Recommended fix:** Paketlenen gerçek Zapret2 Windows executable'ı ve gerçek başlatma argümanlarını belirleyin. Sürücü yükleme ve motor sürecinin durumunu birbirinden ayırın; başarı yalnızca yürütülebilirin gerçek exit/status sonucu ve doğrulanmış süreç/driver durumundan sonra dönsün. Kaynak incelemesinde bu akış tamamlanmış gibi gösterilmesin.

**Potential side effect:** Önceki arayüz beklentileri gerçek runtime komutlarına göre değişebilir; motorun başlatma/çıkış davranışı sürümle eşlenmelidir.

### A6-03 — Sürücü kontrolü .sys/.dll veya yüklenme durumunu doğrulamıyor

**Severity: High.** surucuyu_dogrula executable, xecdi klasörü ve üç Lua dosyasının varlığını denetliyor (src-tauri/dpi-module/src/zapret2.rs:74-128); WinDivert .sys/.dll veya SCM sürücü durumu denetimi yapmıyor. Dosya kontrolü tamamlandığında önceki kod zaten_yuklu döndürüyordu. Bu dönüş yukleme_gerekli olarak düzeltildi; gerçek driver yükleme hâlâ yok.

**Root cause / evidence:** Dosya sistemi kontrolleri bir sürücünün kurulu/yüklü olmasını kanıt olarak kabul etmiş. SurucuHata genel SurucuYuklemeGerekli hatasına çevriliyordu.

**User impact:** Driver hatası yanlış sınıflandırılabilir ve gerçek Windows hata kodu kullanıcıya ulaşmaz.

**Recommended fix:** Gerçek runtime dosya adlarını/sürümlerini ve WinDivert yükleme sonucunu doğrulayın. Açık hata kodunu ve işletim sistemi hata bilgisini koruyun. Source değişikliğiyle ayrıntılı SurucuHatasi dönüşü eklendi (src-tauri/dpi-module/src/dpi.rs:159-205, zapret2.rs:284-300).

**Potential side effect:** Runtime/driver sürümleri arasında dosya ve servis adları farklılaşabilir; desteklenen paketler açıkça sabitlenmeli.

### A6-04 — UAC/yönetici akışı yok

**Severity: High.** Motor yalnızca admin_gerekli true ise IsUserAnAdmin kontrolü yapıyor (src-tauri/dpi-module/src/zapret2.rs:150-165). Tauri command bu boolean değeri çağırandan alıyor (src-tauri/src/lib.rs:319-338); UAC yükseltme/iptal akışı tanımlı değil.

**Root cause / evidence:** Yetki kontrolü var fakat uygulama yükseltme, UAC iptalini ayırt etme veya yükseltilmiş alt işlem sonucu bekleme akışı yok.

**User impact:** Normal kullanıcı yetki yetersiz hatası alır; sürücü kurma/başlatma kullanıcı onayıyla çalıştırılamaz.

**Recommended fix:** Driver işlem türüne özel açık onay ve yönetici işlemi tasarlayın; UAC reddini ayrı hata olarak taşıyın, herhangi bir başarı durumunu süreç/driver doğrulamasına bağlayın.

**Potential side effect:** UAC istemi ve yönetici alt süreci uygulama yaşam döngüsünü uzatır; iptal/timeout/yarım kalmış kurulum senaryoları test edilmelidir.

### A6-05 — Durdurma zorla PID ağacını sonlandırıyor

**Severity: High.** durdur_surec taskkill /F /T çağırıyor (src-tauri/dpi-module/src/process.rs:33-48); PID'nin hâlâ aynı executable'a ait olduğu doğrulanmıyor. Motorun Child handle'ı saklanmıyor ve driver/SCM cleanup akışı yok.

**Root cause / evidence:** Süreç başlatma yalnızca PID döndürüyor ve process kontrolü bu PID'yi harici taskkill komutuna veriyor.

**User impact:** Sert sonlandırma motorun kendi cleanup'ını atlayabilir; PID reuse halinde başka sürece dokunma ihtimali vardır; sürücü durumu temizlenmiş sayılmaz.

**Recommended fix:** Sahip olunan child/process handle üzerinden kontrollü durdurma/timeout/exit-code alıp, driver yükleme mekanizmasının belgelenmiş cleanup akışını bekleyin. Hiçbir hizmeti/sürücüyü sürece ait olduğu kanıtlanmadan durdurmayın.

**Potential side effect:** Durdurma daha uzun sürebilir ve kapanışta bekleme/timeout yönetimi gerekir.

### A6-06 — Frontend'den DPI komutlarına çağrı yolu yok

**Severity: Medium.** Backend status/start/stop komutları kayıtlı (src-tauri/src/lib.rs:175-177,312-354), ancak src/lib/api.ts ve React sayfalarında DPI komut sarmalayıcısı veya Zapret2 ekranı yok.

**Root cause / evidence:** Tauri komutları invoke handler'da bulunuyor, fakat frontend entegrasyonu eklenmemiş.

**User impact:** Kullanıcı uygulama arayüzünden motoru başlatamaz, durduramaz veya gerçek durumunu göremez.

**Recommended fix:** Runtime ve sürücü akışı doğrulandıktan sonra state/error/UAC durumlarını gösterecek frontend ekranı ve frontend-to-Rust invoke yolu ekleyin.

**Potential side effect:** Başlangıç, durdurma ve sürücü yükleme işlemleri için yeni UI onay/iptal durumları gerekir.

## Bu turda yapılan değişiklik

- Sürücü dosyası/klasör hatası artık genel hataya düşürülmüyor; SurucuHatasi içinde mesajı taşınıyor.
- Sadece runtime dosyalarının var olması sürücü yüklenmiş sayılmıyor; sonuç yukleme_gerekli olarak işaretleniyor.
- Başlatılan süreçte stdout/stderr pipe'ları bırakılmıyor; çıkış akışları null'a yönlendirilerek düşmüş reader nedeniyle süreç bloklanması önlendi. Süreç çıkış tanılaması hâlâ yakalanmıyor.

## Testler

- cargo check --manifest-path src-tauri/Cargo.toml: geçti.
- cargo test --manifest-path src-tauri/Cargo.toml -q: 44 birim ve 24 entegrasyon testi geçti.
- cargo test --manifest-path src-tauri/dpi-module/Cargo.toml -q: 56 test geçti.
- cargo fmt --manifest-path src-tauri/Cargo.toml -- --check: geçti.
- npm run build: geçti.
- WinDivert yükleme/boşaltma, SCM sürücü durumu, yönetici UAC, ağ davranışı ve süreç temizliği gerçek Windows masaüstünde çalıştırılmadı.

## Sonuç ve sıra

Aşama 6 tamamlanmış sayılmıyor. Gerçek executable, WinDivert runtime dosyaları, doğrulanmış başlatma profili ve UAC/sürücü yaşam döngüsü bulunmadan motoru çalıştırmak mümkün değil. Bu nedenle yol haritasının sırasını korumak için Aşama 7'ye geçilmedi. Aşama 10 güvenlik denetimi de atlanmadı; henüz başlamadı.