import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api } from "./api";
import type { AppPreferences, SystemSnapshot } from "./types";

export interface AppContextValue {
  preferences: AppPreferences;
  preferencesReady: boolean;
  snapshot: SystemSnapshot | null;
  updatePreferences: (patch: Partial<AppPreferences>) => Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [preferences, setPreferences] = useState<AppPreferences>({
    theme: "dark",
    language: "tr",
    profile: "",
    autostart: false,
    minimize_to_tray: false,
    close_to_tray: false,
    always_on_top: false,
    update_endpoint: "",
    auto_update_check: false,
    last_update_check: "",
    last_update_result: "",
    last_update_version: "",
  });
  const [preferencesReady, setPreferencesReady] = useState(false);
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null);

  const updatePreferences = useCallback(async (patch: Partial<AppPreferences>) => {
    const saved = await api.savePreferences({ ...preferences, ...patch });
    setPreferences(saved);
  }, [preferences]);

  useEffect(() => {
    api.getPreferences().then((prefs) => {
      setPreferences(prefs);
      setPreferencesReady(true);
    });
  }, []);

  return (
    <AppContext.Provider value={{ preferences, preferencesReady, snapshot, updatePreferences }}>
      {children}
    </AppContext.Provider>
  );
}

export function useApp() {
  const context = useContext(AppContext);
  if (!context) throw new Error("useApp must be used within AppProvider");
  return context;
}
