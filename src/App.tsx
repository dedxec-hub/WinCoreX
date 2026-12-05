import { useEffect, useRef, useState } from "react";
import { AlertTriangle, LoaderCircle, RefreshCw } from "lucide-react";
import { I18nProvider, useI18n } from "./lib/i18n";
import { AppProvider, useApp } from "./lib/app-context";
import { isPageAllowed } from "./lib/profiles";
import { ToastProvider } from "./components/ToastProvider";
import { ConfirmProvider } from "./components/ConfirmProvider";
import { UpdaterProvider } from "./lib/updater-context";
import { UpdateNotice } from "./components/UpdateNotice";
import { Sidebar, type PageId } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { ProfileOnboarding } from "./components/ProfileOnboarding";
import { ProfileRestricted } from "./components/ProfileRestricted";
import { DashboardPage } from "./pages/DashboardPage";
import { OptimizationPage } from "./pages/OptimizationPage";
import { DnsPage } from "./pages/DnsPage";
import { MemoryPage } from "./pages/MemoryPage";
import { SecurityPage } from "./pages/SecurityPage";
import { AppsPage } from "./pages/AppsPage";
import { ToolsPage } from "./pages/ToolsPage";
import { HistoryPage } from "./pages/HistoryPage";
import { SettingsPage } from "./pages/SettingsPage";
import { Button } from "./components/ui";

function Shell() {
  const { t } = useI18n();
  const {
    loading,
    backendError,
    snapshot,
    refreshSnapshot,
    preferences,
    preferencesReady,
  } = useApp();
  const [page, setPage] = useState<PageId>("dashboard");
  const profile = preferences.profile;
  const previousProfile = useRef(profile);

  useEffect(() => {
    if (snapshot && !document.documentElement.dataset.theme) {
      document.documentElement.dataset.theme = "dark";
    }
  }, [snapshot]);

  useEffect(() => {
    if (previousProfile.current === profile) return;
    previousProfile.current = profile;
    // Changing to a narrower profile while an unavailable page is open should
    // not leave the user on a module that the new profile hides.
    if (profile && !isPageAllowed(profile, page)) {
      setPage("dashboard");
    }
  }, [page, profile]);

  const renderPage = () => {
    switch (page) {
      case "dashboard":
        return <DashboardPage onNavigate={setPage} />;
      case "optimization":
        return <OptimizationPage onNavigate={setPage} />;
      case "dns":
        return <DnsPage />;
      case "memory":
        return <MemoryPage />;
      case "security":
        return <SecurityPage />;
      case "apps":
        return <AppsPage />;
      case "tools":
        return <ToolsPage />;
      case "history":
        return <HistoryPage />;
      case "settings":
        return <SettingsPage />;
      default:
        return <DashboardPage onNavigate={setPage} />;
    }
  };

  const bootScreen = (
    <div className="grid h-full place-items-center">
      <div className="flex flex-col items-center gap-3">
        <div className="grid h-12 w-12 place-items-center rounded-[12px] border border-[var(--border)] bg-[var(--panel)]">
          {backendError ? (
            <AlertTriangle size={20} className="text-[var(--warning)]" />
          ) : (
            <LoaderCircle
              size={20}
              className="spinner !border-[var(--border)] !border-t-[var(--accent)]"
            />
          )}
        </div>
        <div className="text-center">
          <div className="text-[12px] font-semibold text-[var(--text)]">
            {backendError ? t("error.prefix") : t("common.loading")}
          </div>
          {backendError && (
            <div className="mt-1 max-w-[420px] text-[11px] text-[var(--muted)]">
              {backendError}
            </div>
          )}
        </div>
        {backendError && (
          <Button
            size="sm"
            variant="secondary"
            icon={<RefreshCw size={12} />}
            onClick={() => void refreshSnapshot()}
          >
            {t("common.retry")}
          </Button>
        )}
      </div>
    </div>
  );

  if (!preferencesReady) {
    return (
      <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
        <TitleBar />
        <div className="min-h-0 flex-1">{bootScreen}</div>
      </div>
    );
  }

  // First launch: no profile means the user cannot reach the main shell yet.
  if (!profile) {
    return (
      <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
        <TitleBar />
        <ProfileOnboarding />
      </div>
    );
  }

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
      <TitleBar onOpenSettings={() => setPage("settings")} />
      <UpdateNotice />
      <div className="flex min-h-0 flex-1">
        <Sidebar activePage={page} onNavigate={setPage} />
        <main className="scroll-area relative min-w-0 flex-1 px-6 py-5">
          {loading && !snapshot ? (
            bootScreen
          ) : !isPageAllowed(profile, page) ? (
            <ProfileRestricted
              page={page}
              onOpenSettings={() => setPage("settings")}
            />
          ) : (
            <div key={page} className="h-full">
              {renderPage()}
            </div>
          )}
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
            <UpdaterProvider>
              <Shell />
            </UpdaterProvider>
          </ConfirmProvider>
        </ToastProvider>
      </AppProvider>
    </I18nProvider>
  );
}
