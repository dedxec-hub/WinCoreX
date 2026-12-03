import { useEffect, useState } from "react";
import { AlertTriangle, LoaderCircle, RefreshCw } from "lucide-react";
import { I18nProvider, useI18n } from "./lib/i18n";
import { AppProvider, useApp } from "./lib/app-context";
import { ToastProvider } from "./components/ToastProvider";
import { ConfirmProvider } from "./components/ConfirmProvider";
import { Sidebar, type PageId } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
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
  const { loading, backendError, snapshot, refreshSnapshot } = useApp();
  const [page, setPage] = useState<PageId>("dashboard");

  useEffect(() => {
    if (snapshot && !document.documentElement.dataset.theme) {
      document.documentElement.dataset.theme = "dark";
    }
  }, [snapshot]);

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

  return (
    <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
      <TitleBar onOpenSettings={() => setPage("settings")} />
      <div className="flex min-h-0 flex-1">
        <Sidebar activePage={page} onNavigate={setPage} />
        <main className="scroll-area relative min-w-0 flex-1 px-6 py-5">
          {loading && !snapshot ? (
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
            <Shell />
          </ConfirmProvider>
        </ToastProvider>
      </AppProvider>
    </I18nProvider>
  );
}
