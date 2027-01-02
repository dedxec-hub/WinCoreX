import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { api, normalizeError } from "./api";
import { useI18n, type Language } from "./i18n";
import type { AutoRamSettings, AppPreferences, SystemSnapshot } from "./types";

export interface MetricPoint {
  time: number;
  cpu: number;
  ram: number;
}

interface AppContextValue {
  preferences: AppPreferences;
  profile: AppPreferences["profile"];
  preferencesReady: boolean;
  updatePreferences: (patch: Partial<AppPreferences>) => Promise<void>;
  resetPreferences: () => Promise<void>;
  snapshot: SystemSnapshot | null;
  metrics: MetricPoint[];
  isAdmin: boolean;
  loading: boolean;
  backendError: string | null;
  refreshSnapshot: () => Promise<SystemSnapshot | null>;
  refreshPreferences: () => Promise<void>;
}

export const defaultPreferences: AppPreferences = {
  theme: "dark",
  language: "tr",
  profile: "",
  autostart: false,
  minimize_to_tray: false,
  close_to_tray: false,
  always_on_top: false,
  update_endpoint: "",
  auto_update_check: true,
  last_update_check: "",
  last_update_result: "",
  last_update_version: "",
  startup_sound_enabled: true,
  auto_ram: {
    enabled: false,
    threshold_pct: 50,
    interval_mins: 60,
    notify: false,
  },
};

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const { setLanguage } = useI18n();
  const [preferences, setPreferences] =
    useState<AppPreferences>(defaultPreferences);
  const [preferencesReady, setPreferencesReady] = useState(false);
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);
  const [metrics, setMetrics] = useState<MetricPoint[]>([]);
  const [loading, setLoading] = useState(true);
  const [backendError, setBackendError] = useState<string | null>(null);
  const inFlight = useRef(false);

  const applyTheme = useCallback((theme: AppPreferences["theme"]) => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.colorScheme = theme;
  }, []);

  const applyLanguage = useCallback(
    (language: Language) => {
      setLanguage(language);
      document.documentElement.lang = language;
    },
    [setLanguage],
  );

  const refreshSnapshot = useCallback(async () => {
    if (inFlight.current) return null;
    inFlight.current = true;
    try {
      const next = await api.snapshot();
      setSnapshot(next);
      setBackendError(null);
      setMetrics((previous) => {
        const ram = next.ram_total
          ? (next.ram_used / next.ram_total) * 100
          : 0;
        const point = { time: Date.now(), cpu: next.cpu_percent, ram };
        return [...previous.slice(-59), point];
      });
      return next;
    } catch (error) {
      const normalized = normalizeError(error);
      setBackendError(normalized.message);
      return null;
    } finally {
      inFlight.current = false;
      setLoading(false);
    }
  }, []);

  const refreshPreferences = useCallback(async () => {
    try {
      const next = await api.getPreferences();
      setPreferences(next);
      applyTheme(next.theme);
      applyLanguage(next.language);
    } catch {
      // The UI remains usable with safe defaults if the backend is starting.
    } finally {
      setPreferencesReady(true);
    }
  }, [applyLanguage, applyTheme]);

  useEffect(() => {
    void refreshPreferences();
  }, [refreshPreferences]);

  useEffect(() => {
    applyTheme(preferences.theme);
    applyLanguage(preferences.language);
  }, [preferences.theme, preferences.language, applyLanguage, applyTheme]);

  useEffect(() => {
    void refreshSnapshot();
    const interval = window.setInterval(() => {
      if (!document.hidden) void refreshSnapshot();
    }, 2500);
    return () => window.clearInterval(interval);
  }, [refreshSnapshot]);

  const updatePreferences = useCallback(
    async (patch: Partial<AppPreferences>) => {
      const next = { ...preferences, ...patch };
      setPreferences(next);
      applyTheme(next.theme);
      applyLanguage(next.language);
      try {
        const saved = await api.savePreferences(next);
        setPreferences(saved);
      } catch (error) {
        setPreferences(preferences);
        applyTheme(preferences.theme);
        applyLanguage(preferences.language);
        throw error;
      }
    },
    [applyLanguage, applyTheme, preferences],
  );

  const resetPreferences = useCallback(async () => {
    // Keep the chosen profile: resetting appearance/window preferences must not
    // force the user through onboarding again or change module visibility.
    const next: AppPreferences = {
      ...defaultPreferences,
      profile: preferences.profile,
    };
    setPreferences(next);
    applyTheme(next.theme);
    applyLanguage(next.language);
    const saved = await api.savePreferences(next);
    setPreferences(saved);
  }, [applyLanguage, applyTheme, preferences.profile]);

  const value = useMemo<AppContextValue>(
    () => ({
      preferences,
      profile: preferences.profile,
      preferencesReady,
      updatePreferences,
      resetPreferences,
      snapshot,
      metrics,
      isAdmin: snapshot?.is_admin ?? false,
      loading,
      backendError,
      refreshSnapshot,
      refreshPreferences,
    }),
    [
      preferences,
      preferencesReady,
      updatePreferences,
      resetPreferences,
      snapshot,
      metrics,
      loading,
      backendError,
      refreshSnapshot,
      refreshPreferences,
    ],
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp() {
  const value = useContext(AppContext);
  if (!value) throw new Error("useApp must be used inside AppProvider");
  return value;
}
