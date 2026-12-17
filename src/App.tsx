import { lazy, Suspense, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { RefreshCw } from "lucide-react";
import { I18nProvider, normalizeLanguage, useI18n } from "./lib/i18n";
import { AppProvider, useApp } from "./lib/app-context";
import { api, normalizeError } from "./lib/api";
import { ToastProvider, useToast } from "./components/ToastProvider";
import { ConfirmProvider } from "./components/ConfirmProvider";
import { Sidebar, type PageId } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { SystemDashboard } from "./components/SystemDashboard";
import { ProcessesPage } from "./pages/ProcessesPage";

const CleanupPage = lazy(() =>
  import("./pages/CleanupPage").then((module) => ({ default: module.CleanupPage })),
);
const MemoryPage = lazy(() =>
  import("./pages/MemoryPage").then((module) => ({ default: module.MemoryPage })),
);
const StartupPage = lazy(() =>
  import("./pages/StartupPage").then((module) => ({ default: module.StartupPage })),
);
const SettingsPage = lazy(() =>
  import("./pages/SettingsPage").then((module) => ({ default: module.SettingsPage })),
);

function PageLoader() {
  return (
    <div className="flex h-full items-center justify-center">
      <div className="text-center">
        <div className="grid h-20 w-20 place-items-center rounded-full border border-[var(--border)] bg-[var(--panel)] mb-3">
          <RefreshCw size={28} className="text-[var(--muted-foreground)] animate-spin" />
        </div>
        <p className="text-[12px] text-[var(--text-soft)]" />
      </div>
    </div>
  );
}

function Shell() {
  const { setLanguage, t } = useI18n();
  const { preferences, preferencesReady } = useApp();
  const { success, error } = useToast();
  const [page, setPage] = useState<PageId>("cleanup");
  const [collapsed, setCollapsed] = useState(false);

  useEffect(() => {
    if (preferencesReady) setLanguage(normalizeLanguage(preferences.language));
  }, [preferencesReady, preferences.language, setLanguage]);

  useEffect(() => {
    let active = true;
    const unsubscribe = listen("tray-clean-memory", async () => {
      try {
        const before = await api.memoryInfo();
        const after = await api.cleanMemory();
        if (!active) return;
        const freedMb = Math.max(0, Math.round((before.used - after.used) / (1024 * 1024)));
        success(t("memory.clean"), t("memory.freed_toast", { mb: freedMb }));
      } catch (err) {
        if (!active) return;
        const normalized = normalizeError(err);
        error(t("common.error"), normalized.message);
      }
    });
    return () => {
      active = false;
      unsubscribe.then((off) => off());
    };
  }, [success, error, t]);

  if (!preferencesReady) {
    return (
      <div className="flex h-screen items-center justify-center bg-[var(--bg)]">
        <RefreshCw size={24} className="animate-spin text-[var(--text-soft)]" />
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
      <TitleBar
        minimizeToTray={preferences.minimize_to_tray}
        closeToTray={preferences.close_to_tray}
      />
      <SystemDashboard />
      <div className="flex-1 relative overflow-hidden">
        <Sidebar
          activePage={page}
          onNavigate={setPage}
          collapsed={collapsed}
          onToggleCollapsed={() => setCollapsed((value) => !value)}
        />
        <main
          className={`absolute inset-0 overflow-y-auto p-3 ${collapsed ? "pl-14" : "pl-[180px]"}`}
        >
          <Suspense fallback={<PageLoader />}>
            {(() => {
              switch (page) {
                case "cleanup":
                  return <CleanupPage onNavigate={setPage} />;
                case "memory":
                  return <MemoryPage onNavigate={setPage} />;
                case "startup":
                  return <StartupPage />;
                case "settings":
                  return <SettingsPage onNavigate={setPage} />;
                case "processes":
                  return <ProcessesPage onNavigate={setPage} />;
                default:
                  return <CleanupPage onNavigate={setPage} />;
              }
            })()}
          </Suspense>
        </main>
      </div>
    </div>
  );
}

export default function App() {
  return (
    <I18nProvider>
      <AppProvider>
        <ToastProvider>
          <ConfirmProvider>
            <Shell />
          </ConfirmProvider>
        </ToastProvider>
      </AppProvider>
    </I18nProvider>
  );
}
