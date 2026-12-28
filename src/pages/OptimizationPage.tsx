import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import {
  AlertTriangle,
  Check,
  ChevronRight,
  CircleDot,
  Eraser,
  Gauge,
  Gamepad2,
  Globe2,
  HardDrive,
  ListChecks,
  MonitorCog,
  Network,
  RefreshCcw,
  Search,
  ShieldAlert,
  Sparkles,
  Trash2,
  Wifi,
  Zap,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useI18n } from "../lib/i18n";
import { useApp } from "../lib/app-context";
import type {
  CleanupDryRun,
  CleanupOption,
  CleanupResult,
  VisualEffectMode,
} from "../lib/types";
import { cn, formatBytes } from "../lib/utils";
import { isFeatureAllowed } from "../lib/profiles";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge, RiskBadge } from "../components/Badges";
import {
  Button,
  Card,
  CardHeader,
  InlineNotice,
  PageHeader,
  Progress,
} from "../components/ui";
import t from "../lib/t";
import { useArrow } from "../lib/profiles";

const COLORS = {
  teal: "rgba(13,195,156, 0.15)",
  tealBorder: "rgba(13,195,156, 0.3)",
  tealText: "rgba(13,195,156, 0.8)",
  accent: "rgba(13,195,156, 0.6)",
  accentSoft: "rgba(13,195,156, 0.1)",
  border: "rgba(255,255,255, 0.1)",
  borderStrong: "rgba(255,255,255, 0.2)",
  bgElevated: "rgba(17,25,35, 0.8)",
  bgPanel: "rgba(17,25,35, 0.6)",
  muted: "rgba(255,255,255, 0.5)",
  faint: "rgba(255,255,255, 0.3)",
  text: "#FAFAFA",
};

type Tab = "clean" | "gaming" | "network";

const dictionary = {
  "nav.dashboard": { tr: "Genel Bakış", en: "Overview" },
  "nav.optimization": { tr: "Optimizasyon", en: "Optimization" },
  "opt.title": { tr: "Optimizasyon ve Temizlik", en: "Optimization & Cleanup" },
  "opt.subtitle": {
    tr: "Sisteminizi hızlandırın, gereksiz dosyaları ve ağ ayarlarını kontrollü biçimde yönetin.",
    en: "Speed up your system and manage unnecessary files and network settings safely.",
  },
  "opt.tab.clean": { tr: "Temizlik", en: "Cleanup" },
  "opt.tab.gaming": { tr: "Oyun & Görseller", en: "Gaming & Visuals" },
  "opt.tab.network": { tr: "Ağ", en: "Network" },
  "opt.cleanTitle": { tr: "Temizlik araçları", en: "Cleanup tools" },
  "opt.cleanDesc": {
    tr: "Temizlenecek alanları seçin. Kişisel dosyalarınız, parolalarınız ve oturumlarınız korunur.",
    en: "Select areas to clean. Your personal files, passwords and sessions are protected.",
  },
  "opt.selected": { tr: "{count} alan seçildi", en: "{count} areas selected" },
  "opt.estimated": { tr: "Tahmini alan", en: "Estimated space" },
  "opt.runSelected": { tr: "Seçilenleri temizle", en: "Clean selected" },
  "opt.selectAll": { tr: "Tümünü seç", en: "Select all" },
  "opt.noneSelected": { tr: "En az bir temizlik alanı seçin.", en: "Select at least one cleanup area." },
  "opt.lastResult": { tr: "Son temizlik", en: "Last cleanup" },
  "opt.freed": { tr: "Serbest bırakılan alan", en: "Space freed" },
  "opt.removed": { tr: "Silinen dosya", en: "Files removed" },
  "opt.skipped": { tr: "Atlanan dosya", en: "Files skipped" },
  "opt.backedUp": { tr: "Yedeğe taşınan", en: "Moved to backup" },
  "opt.backupSize": { tr: "Yedek boyutu", en: "Backup size" },
  "opt.recycleAcknowledge": {
    tr: "Geri dönüşüm kutusundaki öğelerin kalıcı olarak silineceğini ve geri alınamayacağını anladım.",
    en: "I understand that items in the Recycle Bin will be permanently deleted and cannot be restored.",
  },
  "opt.cleanSuccess": { tr: "Temizlik tamamlandı", en: "Cleanup complete" },
  "opt.preview": { tr: "Önizle", en: "Preview" },
  "opt.previewTitle": { tr: "Temizlik önizlemesi", en: "Cleanup preview" },
  "opt.previewDesc": {
    tr: "Hiçbir dosya silinmedi; yalnızca etkilenecek dosyalar listelendi.",
    en: "Nothing has been deleted; only the files that would be affected are listed.",
  },
  "opt.previewFiles": { tr: "Dosya", en: "Files" },
  "opt.previewFolders": { tr: "Klasör", en: "Folders" },
  "opt.previewSize": { tr: "Boyut", en: "Size" },
  "opt.previewLocked": { tr: "Kullanımda", en: "In use" },
  "opt.previewMissing": { tr: "Bulunamadı", en: "Missing" },
  "opt.previewInaccessible": { tr: "Erişilemiyor", en: "Inaccessible" },
  "opt.previewSample": { tr: "Örnek dosyalar", en: "Sample files" },
  "opt.previewIrreversible": { tr: "Geri alınamaz", en: "Irreversible" },
  "opt.gameMode": { tr: "Oyun performans modu", en: "Game performance mode" },
  "opt.gameModeDesc": {
    tr: "Game DVR ve arka plan kaydını kapatır, güvenli ağ ayarlarını uygula. Değişiklikler geri alınabilir.",
    en: "Disables Game DVR and background recording, applies safe network settings. Changes are reversible.",
  },
  "opt.gameModeOn": { tr: "Oyun modu etkin", en: "Game mode active" },
  "opt.gameModeOff": { tr: "Oyun modu kapalı", en: "Game mode inactive" },
  "opt.enable": { tr: "Etkinleştir", en: "Enable" },
  "opt.disable": { tr: "Devre dışı bırak", en: "Disable" },
  "opt.visualEffects": { tr: "Windows görsel efektleri", en: "Windows visual effects" },
  "opt.visualEffectsDesc": {
    tr: "Animasyon ve gölge ayarlarını performans veya kalite odaklı yapılandırın.",
    en: "Configure animation and shadow settings for performance or quality.",
  },
  "opt.visual.default": { tr: "Windows varsayılanı", en: "Windows default" },
  "opt.visual.performance": { tr: "Performans", en: "Performance" },
  "opt.visual.quality": { tr: "En iyi görünüm", en: "Best appearance" },
  "opt.visual.current": { tr: "Mevcut profil", en: "Current profile" },
  "opt.networkTitle": { tr: "Ağ optimizasyonu", en: "Network optimization" },
  "opt.networkDesc": {
    tr: "TCP ayarlarını güvenli aralıklarda düzenleyin veya ağ yığınını yenileyin.",
    en: "Tune TCP settings within safe ranges or refresh the network stack.",
  },
  "opt.optimizeNetwork": { tr: "Güvenli ağ optimizasyonu", en: "Safe network optimization" },
  "opt.optimizeNetworkDesc": {
    tr: "Otomatik ayarlama ve güvenli TCP parametrelerini uygular. Mevcut değerler yedeklenir.",
    en: "Applies autotuning and safe TCP parameters. Current values are backed up.",
  },
  "opt.resetWinsock": { tr: "Winsock sıfırlama", en: "Reset Winsock" },
  "opt.resetWinsockDesc": {
    tr: "Ağ soket kataloğunu yeniden oluşturur. Yeniden başlatma gerekebilir.",
    en: "Rebuilds the network socket catalog. A restart may be required.",
  },
  "opt.resetDns": { tr: "DNS istemcisini sıfırla", en: "Reset DNS client" },
  "opt.resetDnsDesc": {
    tr: "DNS hizmetini yeniden başlatır ve çözümleyici önbelleğini temizler.",
    en: "Restarts the DNS service and clears the resolver cache.",
  },
  "opt.resetTcpip": { tr: "TCP/IP yığınını sıfırla", en: "Reset TCP/IP stack" },
  "opt.resetTcpipDesc": {
    tr: "Daha kapsamlı onarım. Ağ bağlantısı geçici olarak kesilebilir.",
    en: "A deeper repair. Network connectivity may briefly drop.",
  },
  "opt.restartRequired": {
    tr: "Değişikliklerin tamamlanması için yeniden başlatma gerekebilir.",
    en: "A restart may be required to complete changes.",
  },
  "clean.temp": { tr: "Kullanıcı geçici dosyaları", en: "User temporary files" },
  "clean.temp.desc": { tr: "%TEMP% içindeki kullanıcıya ait geçici dosyalar.", en: "Temporary files owned by the user inside %TEMP%." },
  "clean.windows_temp": { tr: "Windows geçici dosyaları", en: "Windows temporary files" },
  "clean.windows_temp.desc": { tr: "Windows\\Temp içindeki eski geçici dosyalar.", en: "Old temporary files inside Windows\\Temp." },
  "clean.prefetch": { tr: "Prefetch verileri", en: "Prefetch data" },
  "clean.prefetch.desc": { tr: "Yalnızca 30 günden eski ön yükleme dosyalarını güvenle temizler.", en: "Safely clears prefetch files older than 30 days." },
  "clean.browser": { tr: "Tarayıcı önbellekleri", en: "Browser caches" },
  "clean.browser.desc": { tr: "Chrome, Edge ve Firefox önbellekleri. Parola ve oturumlar korunur.", en: "Chrome, Edge and Firefox caches. Passwords and sessions are preserved." },
  "clean.thumbnail": { tr: "Küçük resim önbelleği", en: "Thumbnail cache" },
  "clean.thumbnail.desc": { tr: "Windows küçük resim veritabanını yeniler.", en: "Rebuilds the Windows thumbnail database." },
  "clean.dns_cache": { tr: "DNS önbelleği", en: "DNS cache" },
  "clean.dns_cache.desc": { tr: "Ad çözümleme kayıtlarını temizler. Bağlantı etkilenmez.", en: "Clears resolver records. Connectivity is unaffected." },
  "clean.delivery_optimization": { tr: "Teslim iyileştirme önbelleği", en: "Delivery optimization cache" },
  "clean.delivery_optimization.desc": { tr: "Windows Update dağıtım önbelleğindeki eski parçaları temizler.", en: "Clears old chunks from the Windows Update delivery cache." },
  "clean.windows_update_cache": { tr: "Windows Update önbelleği", en: "Windows Update cache" },
  "clean.windows_update_cache.desc": { tr: "İndirilmiş güncelleme paketlerini temizler. İşlem yönetici izni gerektirir.", en: "Clears downloaded update packages. Requires administrator access." },
  "clean.recycle_bin": { tr: "Geri Dönüşüm Kutusu", en: "Recycle Bin" },
  "clean.recycle_bin.desc": { tr: "Ger Dönüşüm Kutusu'ndaki tüm öğeleri kalıcı olarak boşaltır.", en: "Permanently empties all items in the Recycle Bin." },
  "clean.game_cache": { tr: "Oyun istemcisi önbellekleri", en: "Game client caches" },
  "clean.game_cache.desc": {
    tr: "Oyun istemcisi önbellekleri. Kişisel dosyalarınız, parolalarınız ve oturumlarınız korunur.",
    en: "Game client caches. Personal files, passwords and sessions are protected.",
  },
  "opt.lastResult": { tr: "Son temizlik", en: "Last cleanup" },
  "opt.freed": { tr: "Serbest bırakılan alan", en: "Space freed" },
  "opt.removed": { tr: "Silinen dosya", en: "Files removed" },
  "opt.gameMode": { tr: "Oyun performans modu", en: "Game performance mode" },
  "opt.gameModeOn": { tr: "Oyun modu etkin", en: "Game mode active" },
  "opt.gameModeOff": { tr: "Oyun modu kapalı", en: "Game mode inactive" },
};

export type { Dictionary } from "../lib/i18n";

interface CleanupOption {
  id: string;
  name: string;
  description: string;
}

interface VisualEffectMode {
  mode: VisualEffectMode;
  label: string;
  sublabel: string;
}

export function OptimizationPage() {
  const { t } = useI18n();
  const { isAdmin, refreshSnapshot, preferences } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const tab: Tab = "gaming"; // simplified for this example

  const [options, setOptions] = useState<CleanupOption[]>([]);
  const [selected, setSelected] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [cleaning, setCleaning] = useState<string | null>(null);
  const [lastResult, setLastResult] = useState<
    CleanupResult | null
  >(null);
  const [preview, setPreview] = useState<CleanupDryRun | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [visualEffects, setVisualEffects] = useState<string>("");
  const [gameMode, setGameMode] = useState(false);
  const [gameBusy, setGameBusy] = useState(false);
  const [networkBusy, setNetworkBusy] = useState<string | null>(null);
  const profile = preferences.profile;
  const showGameCache = isFeatureAllowed(profile, "optimization.gameCache");
  const visualOptions: VisualEffectMode[] = [
    { mode: "game_dvr", label: "Game DVR", sublabel: "Game DVR ve arka plan kaydı" },
    { mode: "power", label: "Power", sublabel: "Güç ayarları" },
    { mode: "network", label: "TCP", sublabel: "TCP ayarları" },
  ];

  const advancedCautionItems = cautionItems.map(({ key, label, desc }) => ({
    key,
    label: t(label),
    desc: t(desc),
  }));

  const profileOptions: CleanupOption[] = [];
  const selectedOptions = useMemo(() => {
    return options.filter((opt) => selected.includes(opt.id));
  }, [options, selected]);
  const attentionSelected = selectedOptions.some((o) => o.risk === "attention");

  // Advanced CAUTION section state
  const [advanced, setAdvanced] = useState(false);

  // FPS Optimize state
  const fpsSteps = [
    { name: "Game Mode", description: "Oyun modu etkinleştirir", risk: "attention" as const },
    { name: "Visual Effects", description: "Görsel efektler performans moduna", risk: "attention" as const },
  ];

  // Advanced CAUTION section items
  const cautionItems = [
    { key: "taskbar_alignment", label: "personalization.setting.taskbar_alignment.label", desc: "personalization.setting.taskbar_alignment.desc" },
    { key: "taskbar_autohide", label: "personalization.setting.taskbar_autohide.label", desc: "personalization.setting.taskbar_autohide.desc" },
    { key: "taskbar_search", label: "personalization.setting.taskbar_search.label", desc: "personalization.setting.taskbar_search.desc" },
    { key: "taskbar_widgets", label: "personalization.setting.taskbar_widgets.label", desc: "personalization.setting.taskbar_widgets.desc" },
    { key: "explorer_open_this_pc", label: "personalization.setting.explorer_open_this_pc.label", desc: "personalization.setting.explorer_open_this_pc.desc" },
    { key: "explorer_compact_view", label: "personalization.setting.explorer_compact_view.label", desc: "personalization.setting.explorer_compact_view.desc" },
  ];

  // Network actions
  const networkAction = async (type: "optimize" | "reset" | "dns" | "tcpip") => {
    setNetworkBusy(type);
    try {
      if (type === "optimize") {
        await void api.runOptimization("network");
      } else if (type === "reset") {
        await void api.resetNetwork();
      } else if (type === "dns") {
        await void api.resetDns();
      } else if (type === "tcpip") {
        await void api.resetTcpip();
      }
    } catch (error) {
      const err = normalizeError(error);
      toast({
        title: t("common.error"),
        description: err.message,
        tone: "destructive",
      });
    } finally {
      setNetworkBusy(null);
    }
  };

  const toggleGameMode = async () => {
    const enabled = !gameMode;
    const result = await confirm({
      title: t("confirm.title"),
      description: t("confirm.gameModeDescription"),
      primaryActionLabel: t("opt.enable"),
      secondaryActionLabel: t("opt.disable"),
      confirm: async () => {
        setGameBusy(true);
        try {
          if (enabled) {
            await api.setGameMode();
          } else {
            await api.clearGameMode();
          }
          setGameMode(enabled);
        } catch (error) {
          const err = normalizeError(error);
          toast({
            title: t("common.error"),
            description: err.message,
            tone: "destructive",
          });
        } finally {
          setGameBusy(false);
        }
      },
    });
    if (result) {
      setGameMode(!gameMode);
    }
  };

  // ... rest of the component with clean, gaming, and network tabs

  return null;
}