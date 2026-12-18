import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";

export type Language = "tr" | "en";

/**
 * Accepts the values that can reach us from the preferences file, an older
 * build, or a hand-edited JSON file ("tr", "TR", "Turkish", "Türkçe"…) and
 * folds them onto the two languages the interface actually ships.
 */
export function normalizeLanguage(value: unknown): Language {
  if (typeof value !== "string") return "tr";
  const raw = value.trim().toLowerCase();
  if (!raw) return "tr";
  if (
    raw === "tr" ||
    raw === "tr-tr" ||
    raw === "tr_tr" ||
    raw === "turkish" ||
    raw === "türkçe" ||
    raw === "turkce"
  ) {
    return "tr";
  }
  return "en";
}

const trDic: Record<string, string> = {
  // Settings
  "settings.title": "Ayarlar",
  "settings.theme": "Tema",
  "settings.theme_desc": "Arayüz görünümü",
  "settings.theme_dark": "Koyu",
  "settings.theme_light": "Açık",
  "settings.language": "Dil",
  "settings.language_desc": "Arayüz dili",
  "settings.language_tr": "Türkçe",
  "settings.language_en": "İngilizce",
  "settings.autostart": "Otomatik başlatma",
  "settings.autostart_desc": "Windows açıldığında uygulamayı başlat",
  "settings.minimize_to_tray": "Tepsiye küçült",
  "settings.minimize_to_tray_desc": "Küçültüldüğünde görev çubuğunda gizle",
  "settings.close_to_tray": "Kapatınca gizle",
  "settings.close_to_tray_desc": "Kapat düğmesi uygulamayı kapatmaz, tepsiye alır",
  "settings.always_on_top": "Her zaman üstte",
  "settings.always_on_top_desc": "Pencereyi diğer pencerelerin üstünde tut",
  "settings.auto_update_check": "Otomatik güncelleme",
  "settings.auto_update_check_desc": "Açılışta yeni sürüm var mı diye kontrol et",

  // Common
  "common.loading": "Yükleniyor...",
  "common.retry": "Yeniden dene",
  "common.save": "Kaydet",
  "common.cancel": "İptal",
  "common.ok": "Tamam",
  "common.error": "Hata",
  "common.refresh": "Yenile",
  "common.saved": "Tercihler kaydedildi.",

  // Confirmation
  "confirm.risk_low": "Düşük risk",
  "confirm.risk_attention": "Dikkat gerektirir",
  "confirm.risk_high": "Yüksek risk",

  // Updates
  "settings.update_available": "Güncelleme mevcut",
  "settings.upToDate": "Güncel",
  "settings.updateCheckFailed": "Güncelleme kontrolü başarısız",
  "settings.updateError.config": "Yapılandırma hatası",
  "settings.updateError.network": "Ağ hatası",
  "settings.updateError.signature": "İmza hatası",
  "settings.updateError.generic": "Bilinmeyen hata",

  // Navigation
  "nav.group.system": "Sistem",
  "nav.group.app": "Uygulama",
  "nav.home": "Ana Sayfa",
  "nav.pc_hizlandirma": "PC Hızlandırma",
  "nav.temizleme": "Temizleme",
  "nav.bellek_temizleme": "Bellek Temizleyici",
  "nav.baslangic": "Başlangıç",
  "nav.islemler": "İşlemler",
  "nav.settings": "Ayarlar",

  // Home screen
  "home.bilgisayar_hizlandirma": "Bilgisayar Hızlandırma",
  "home.ram_kullanimi": "RAM Kullanımı",
  "home.gecici_dosya": "Geçici Dosyalar",
  "home.hizlandir": "Hızlandır",
  "home.freed_toast": "{mb} MB alan açıldı",
  "home.sistem_durumu": "Sistem Durumu",
  "home.acik_uygulamalar": "Açık Uygulamalar",
  "home.derin_temizleme": "Derin Temizleme",
  "home.baslangic": "Başlangıç",
  "home.son_kontrol": "Son kontrol",
  "home.saglikli": "Sistem sağlıklı",
  "home.uygulama_sayisi": "uygulama çalışıyor",
  "home.disk_kullanimi": "Disk C: kullanımı",

  // Dashboard
  "dashboard.cpu": "İşlemci",
  "dashboard.ram": "RAM",
  "dashboard.disk": "Disk",
  "dashboard.health": "Sistem Sağlığı",
  "dashboard.score": "Skor",
  "dashboard.used": "Kullanılan",
  "dashboard.free": "Boş",
  "dashboard.total": "Toplam",
  "dashboard.status": "Durum",
  "dashboard.healthy": "Sistem Sağlıklı",
  "dashboard.attention": "Dikkat",
  "dashboard.critical": "Kritik",
  "dashboard.boost": "Hızlandır",

  // Cleanup
  "cleanup.title": "PC Hızlandırma",
  "cleanup.scan": "Taranıyor...",
  "cleanup.clean": "Temizle",
  "cleanup.dry_run": "Önizleme",
  "cleanup.freed": "Kazanılan alan",
  "cleanup.files": "dosya",
  "cleanup.confirm": "Temizlemeyi onayla",
  "cleanup.risk_safe": "Güvenli",
  "cleanup.risk_attention": "Dikkat",
  "cleanup.risk_critical": "Kritik",
  "cleanup.admin_required": "Yönetici izni gerekli",
  "cleanup.nothing_selected": "Seçilen öğe yok",
  "cleanup.backup_enabled": "Yedekle",
  "cleanup.backup_tooltip": "Silinen dosyalar geri alınabilir şekilde yedeklenir",
  "cleanup.backup_description": "Yedekleme yapmadan işlemleri sonlandır",
  "cleanup.select_all": "Hepsini seç",
  "cleanup.select_none": "Hepsini kaldır",
  "cleanup.selected_count": "{count} / {total} seçili",
  "cleanup.empty": "Temizleme seçeneği bulunamadı.",
  "cleanup.reclaimed": "{size} kazanıldı · {files} dosya",
  "cleanup.recycle_backup_error": "Geri dönüşüm kutusu yedeklenemez. Yedeği kapatın veya bu seçeneği kaldırın.",
  "cleanup.recycle_title": "Geri dönüşüm kutusu kalıcı olarak boşaltılacak",
  "cleanup.recycle_description": "Bu işlem Geri Dönüşüm Kutusu içeriğini kalıcı olarak siler. Uygulama yedeği veya geri alma seçeneği yoktur. Devam etmek için bunu ayrıca onaylayın.",
  "cleanup.recycle_confirm": "Kalıcı olarak boşalt",
  "cleanup.impact": "Önizleme: {files} dosya, {size}. Kullanımda/erişilemeyen: {locked}.",
  "cleanup.impact_backup": "Dosyalar geri yüklenebilir yedeğe taşınacak.",
  "cleanup.impact_permanent": "Dosyalar kalıcı olarak silinebilir.",

  // Memory
  "memory.title": "RAM Temizleyici",
  "memory.clean": "RAM Belleğini Temizle",
  "memory.clean_short": "Temizle",
  "memory.freed_toast": "RAM temizlendi: {mb} MB alan açıldı",
  "memory.realtime": "Gerçek zamanlı",
  "memory.available": "Kullanılabilir",
  "memory.commit": "Taahhüt belleği",
  "memory.used": "Kullanılan",
  "memory.usage": "Kullanım",
  "memory.boost_done": "Hızlandırma tamamlandı.",

  // Startup
  "startup.title": "Başlangıç Uygulamaları",
  "startup.description": "Yalnızca mevcut kullanıcının başlangıç girdileri. Sistem bileşenleri korunur.",
  "startup.empty": "Başlangıç uygulaması bulunamadı.",
  "startup.enabled": "Açık",
  "startup.disabled": "Kapalı",
  "startup.disable": "Devre dışı",
  "startup.enable": "Etkinleştir",

  // Processes
  "processes.title": "Açık Uygulamalar",
  "processes.subtitle": "RAM'i en çok kullanan açık uygulamalar. Kapatmak için Kapat'a bas.",
  "processes.pid": "PID",
  "processes.name": "Uygulama",
  "processes.memory": "Bellek",
  "processes.actions": "Eylem",
  "processes.no_processes": "Açık uygulama bulunamadı.",
  "processes.kill_confirm": "Bu uygulamayı kapatmak istediğinize emin misiniz?",
  "processes.killed": "Uygulama kapatıldı.",
  "processes.process": "Uygulama",
  "processes.ended": "kapatıldı.",
  "processes.shown": "Gösterilen",
  "processes.of": "/",
  "processes.sort_asc": "Artan sırala",
  "processes.sort_desc": "Azalan sırala",
  "processes.end_task": "Kapat",
  "processes.total": "Toplam",
};

const enDic: Record<string, string> = {
  // Settings
  "settings.title": "Settings",
  "settings.theme": "Theme",
  "settings.theme_desc": "Interface appearance",
  "settings.theme_dark": "Dark",
  "settings.theme_light": "Light",
  "settings.language": "Language",
  "settings.language_desc": "Interface language",
  "settings.language_tr": "Turkish",
  "settings.language_en": "English",
  "settings.autostart": "Autostart",
  "settings.autostart_desc": "Launch the app when Windows starts",
  "settings.minimize_to_tray": "Minimize to tray",
  "settings.minimize_to_tray_desc": "Hide from the taskbar when minimized",
  "settings.close_to_tray": "Hide on close",
  "settings.close_to_tray_desc": "The close button hides the window instead of exiting",
  "settings.always_on_top": "Always on top",
  "settings.always_on_top_desc": "Keep the window above other windows",
  "settings.auto_update_check": "Auto-update",
  "settings.auto_update_check_desc": "Check for a newer build at launch",

  // Common
  "common.loading": "Loading...",
  "common.retry": "Retry",
  "common.save": "Save",
  "common.cancel": "Cancel",
  "common.ok": "OK",
  "common.error": "Error",
  "common.refresh": "Refresh",
  "common.saved": "Preferences saved.",

  // Confirmation
  "confirm.risk_low": "Low risk",
  "confirm.risk_attention": "Requires attention",
  "confirm.risk_high": "High risk",

  // Updates
  "settings.update_available": "Update available",
  "settings.upToDate": "Up to date",
  "settings.updateCheckFailed": "Update check failed",
  "settings.updateError.config": "Configuration error",
  "settings.updateError.network": "Network error",
  "settings.updateError.signature": "Signature error",
  "settings.updateError.generic": "Unknown error",

  // Navigation
  "nav.group.system": "System",
  "nav.group.app": "App",
  "nav.home": "Home",
  "nav.pc_hizlandirma": "PC Speedup",
  "nav.temizleme": "Cleanup",
  "nav.bellek_temizleme": "Memory Cleaner",
  "nav.baslangic": "Startup",
  "nav.islemler": "Active Apps",
  "nav.settings": "Settings",

  // Home screen
  "home.bilgisayar_hizlandirma": "PC Speedup",
  "home.ram_kullanimi": "Memory Usage",
  "home.gecici_dosya": "Temporary Files",
  "home.hizlandir": "Boost",
  "home.freed_toast": "{mb} MB freed",
  "home.sistem_durumu": "System Status",
  "home.acik_uygulamalar": "Active Apps",
  "home.derin_temizleme": "Deep Cleanup",
  "home.baslangic": "Startup",
  "home.son_kontrol": "Last check",
  "home.saglikli": "System healthy",
  "home.uygulama_sayisi": "apps running",
  "home.disk_kullanimi": "Disk C: usage",

  // Dashboard
  "dashboard.cpu": "CPU",
  "dashboard.ram": "Memory",
  "dashboard.disk": "Disk",
  "dashboard.health": "System Health",
  "dashboard.score": "Score",
  "dashboard.used": "Used",
  "dashboard.free": "Free",
  "dashboard.total": "Total",
  "dashboard.status": "Status",
  "dashboard.healthy": "System Healthy",
  "dashboard.attention": "Attention",
  "dashboard.critical": "Critical",
  "dashboard.boost": "Boost",

  // Cleanup
  "cleanup.title": "PC Speedup",
  "cleanup.scan": "Scanning...",
  "cleanup.clean": "Clean",
  "cleanup.dry_run": "Preview",
  "cleanup.freed": "Space reclaimed",
  "cleanup.files": "files",
  "cleanup.confirm": "Confirm cleanup",
  "cleanup.risk_safe": "Safe",
  "cleanup.risk_attention": "Attention",
  "cleanup.risk_critical": "Critical",
  "cleanup.admin_required": "Admin required",
  "cleanup.nothing_selected": "Nothing selected",
  "cleanup.backup_enabled": "Backup",
  "cleanup.backup_tooltip": "Files deleted are backed up for restore",
  "cleanup.backup_description": "Terminate processes without backup",
  "cleanup.select_all": "Select all",
  "cleanup.select_none": "Clear all",
  "cleanup.selected_count": "{count} / {total} selected",
  "cleanup.empty": "No cleanup options found.",
  "cleanup.reclaimed": "{size} reclaimed · {files} files",
  "cleanup.recycle_backup_error": "The recycle bin cannot be backed up. Turn the backup off or remove this option.",
  "cleanup.recycle_title": "The recycle bin will be emptied permanently",
  "cleanup.recycle_description": "This permanently deletes everything in the Recycle Bin. There is no app backup and no undo. Confirm separately to continue.",
  "cleanup.recycle_confirm": "Empty permanently",
  "cleanup.impact": "Preview: {files} files, {size}. In use/inaccessible: {locked}.",
  "cleanup.impact_backup": "Files will be moved to a restorable backup.",
  "cleanup.impact_permanent": "Files may be deleted permanently.",

  // Memory
  "memory.title": "RAM Cleaner",
  "memory.clean": "Clean RAM",
  "memory.clean_short": "Clean",
  "memory.freed_toast": "RAM cleaned: {mb} MB freed",
  "memory.realtime": "Real-time",
  "memory.available": "Available",
  "memory.commit": "Commit memory",
  "memory.used": "Used",
  "memory.usage": "Usage",
  "memory.boost_done": "Boost completed.",

  // Startup
  "startup.title": "Startup Apps",
  "startup.description": "Current-user startup entries only. Windows components are protected.",
  "startup.empty": "No startup apps found.",
  "startup.enabled": "Enabled",
  "startup.disabled": "Disabled",
  "startup.disable": "Disable",
  "startup.enable": "Enable",

  // Processes
  "processes.title": "Active Apps",
  "processes.subtitle": "Apps using the most RAM right now. Press End to close one.",
  "processes.pid": "PID",
  "processes.name": "App",
  "processes.memory": "Memory",
  "processes.actions": "Action",
  "processes.no_processes": "No active apps found.",
  "processes.kill_confirm": "Are you sure you want to close this app?",
  "processes.killed": "App closed.",
  "processes.process": "App",
  "processes.ended": "closed.",
  "processes.shown": "Shown",
  "processes.of": "of",
  "processes.sort_asc": "Sort ascending",
  "processes.sort_desc": "Sort descending",
  "processes.end_task": "End",
  "processes.total": "Total",
};

type Translate = (key: string, vars?: Record<string, string | number>) => string;

const I18nContext = createContext<{
  language: Language;
  setLanguage: (lang: Language) => void;
  t: Translate;
}>({
  language: "tr",
  setLanguage: () => {},
  t: (key: string) => key,
});

export const I18nProvider = ({
  children,
  defaultLanguage = "tr",
  language: initialLanguage,
}: {
  children: ReactNode;
  defaultLanguage?: Language;
  language?: Language;
}) => {
  const [language, setLang] = useState<Language>(() =>
    normalizeLanguage(initialLanguage ?? defaultLanguage),
  );

  const setLanguage = useCallback((next: Language) => {
    const normalized = normalizeLanguage(next);
    setLang(normalized);
    if (typeof document !== "undefined") {
      document.documentElement.lang = normalized;
    }
  }, []);

  const t = useCallback<Translate>(
    (key, vars) => {
      const dictionary = language === "tr" ? trDic : enDic;
      let value = dictionary[key] ?? trDic[key] ?? key;
      if (vars) {
        for (const [name, replacement] of Object.entries(vars)) {
          value = value.split(`{${name}}`).join(String(replacement));
        }
      }
      return value;
    },
    [language],
  );

  const contextValue = useMemo(
    () => ({ language, setLanguage, t }),
    [language, setLanguage, t],
  );

  return <I18nContext.Provider value={contextValue}>{children}</I18nContext.Provider>;
};

export const useI18n = () => useContext(I18nContext);
export { trDic, enDic };
export default { trDic, enDic };
