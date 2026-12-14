import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { AlertTriangle, LoaderCircle, RefreshCw } from "lucide-react";
import { I18nProvider, useI18n } from "./lib/i18n";
import { api, normalizeError } from "./lib/api";
import { AppProvider, useApp } from "./lib/app-context";
import { isPageAllowed, resolveProfileSection } from "./lib/profiles";
import { ToastProvider, useToast } from "./components/ToastProvider";
import { ConfirmProvider } from "./components/ConfirmProvider";
import { UpdaterProvider } from "./lib/updater-context";
import { UpdateNotice } from "./components/UpdateNotice";
import { Sidebar, defaultPageSection, PAGE_SECTIONS, type PageId } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { ProfileOnboarding } from "./components/ProfileOnboarding";
import { ProfileRestricted } from "./components/ProfileRestricted";
import { Button } from "./components/ui";
import type { ActiveOperation } from "./lib/types";

// Route-based code-splitting: each page is loaded on demand so the initial
// bundle only contains the shell and the default page.
const DashboardPage = lazy(() =>
  import("./pages/DashboardPage").then((module) => ({ default: module.DashboardPage })),
);
const OptimizationPage = lazy(() =>
  import("./pages/OptimizationPage").then((module) => ({ default: module.OptimizationPage })),
);
const PersonalizationPage = lazy(() =>
  import("./pages/PersonalizationPage").then((module) => ({ default: module.PersonalizationPage })),
);
const PrivacyPage = lazy(() =>
  import("./pages/PrivacyPage").then((module) => ({ default: module.PrivacyPage })),
);
const DnsPage = lazy(() =>
  import("./pages/DnsPage").then((module) => ({ default: module.DnsPage })),
);
const MemoryPage = lazy(() =>
  import("./pages/MemoryPage").then((module) => ({ default: module.MemoryPage })),
);
const SecurityPage = lazy(() =>
  import("./pages/SecurityPage").then((module) => ({ default: module.SecurityPage })),
);
const AppsPage = lazy(() =>
  import("./pages/AppsPage").then((module) => ({ default: module.AppsPage })),
);
const ToolsPage = lazy(() =>
  import("./pages/ToolsPage").then((module) => ({ default: module.ToolsPage })),
);
const HistoryPage = lazy(() =>
  import("./pages/HistoryPage").then((module) => ({ default: module.HistoryPage })),
);
const SettingsPage = lazy(() =>
  import("./pages/SettingsPage").then((module) => ({ default: module.SettingsPage })),
);
const XecDpiPage = lazy(() =>
  import("./pages/XecDpiPage").then((module) => ({ default: module.XecDpiPage })),
);

function PageLoader() {
  return (
    <div className="grid h-full min-h-[240px] place-items-center">
      <div className="grid h-10 w-10 place-items-center rounded-[10px] border border-[var(--border)] bg-[var(--panel)]">
        <LoaderCircle
          size={18}
          className="spinner !border-[var(--border)] !border-t-[var(--accent)]"
        />
      </div>
    </div>
  );
}

function Shell() {
  const { t } = useI18n();
  const toast = useToast();
  const {
    loading,
    backendError,
    snapshot,
    refreshSnapshot,
    preferences,
    preferencesReady,
  } = useApp();
  const [page, setPage] = useState<PageId>("dashboard");
  const [sections, setSections] = useState<Partial<Record<PageId, string>>>({});
  const [activeOperations, setActiveOperations] = useState<ActiveOperation[]>([]);
  const operationPollInFlight = useRef(false);
  const profile = preferences.profile;
  const previousProfile = useRef(profile);

  useEffect(() => {
    let mounted = true;
    const refreshOperations = async () => {
      if (operationPollInFlight.current) return;
      operationPollInFlight.current = true;
      try {
        const next = await api.activeOperations();
        if (mounted) setActiveOperations(next);
      } catch {
        if (mounted) setActiveOperations([]);
      } finally {
        operationPollInFlight.current = false;
      }
    };
    void refreshOperations();
    const timer = window.setInterval(() => void refreshOperations(), 400);
    return () => {
      mounted = false;
      window.clearInterval(timer);
    };
  }, []);

  const cancelActiveOperation = async (operation: ActiveOperation) => {
    try {
      await api.cancelOperation(operation.id);
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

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
    // Sanitize stored sections as well: a technical section selected in
    // Advanced must not remain active after switching to Personal or Gaming.
    if (profile) {
      setSections((previous) => {
        const next = { ...previous };
        for (const id of Object.keys(PAGE_SECTIONS) as PageId[]) {
          if (next[id]) {
            next[id] = resolveProfileSection(
              profile,
              id,
              PAGE_SECTIONS[id] ?? [],
              next[id],
            );
          }
        }
        return next;
      });
    }
  }, [page, profile]);

  const sectionFor = (id: PageId) =>
    resolveProfileSection(
      profile,
      id,
      PAGE_SECTIONS[id] ?? [],
      sections[id] ?? defaultPageSection(id),
    );
  const selectSection = (id: PageId, section: string) =>
    setSections((previous) => ({ ...previous, [id]: section }));

  const renderPage = () => {
    switch (page) {
      case "dashboard":
        return <DashboardPage onNavigate={setPage} />;
      case "optimization":
        return <OptimizationPage onNavigate={setPage} section={sectionFor("optimization")} />;
      case "personalization":
        return (
          <PersonalizationPage
            onNavigate={setPage}
            onManageVisualEffects={() => {
              setPage("optimization");
              selectSection("optimization", "gaming");
            }}
          />
        );
      case "privacy":
        return <PrivacyPage />;
      case "dns":
        return <DnsPage />;
      case "xecdi":
        return <XecDpiPage section={sectionFor("xecdi")} />;
      case "memory":
        return <MemoryPage />;
      case "security":
        return <SecurityPage section={sectionFor("security")} />;
      case "apps":
        return <AppsPage />;
      case "tools":
        return <ToolsPage section={sectionFor("tools")} />;
      case "history":
        return <HistoryPage section={sectionFor("history")} />;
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
        <Sidebar
          activePage={page}
          activeSections={sections}
          onNavigate={setPage}
          onSectionSelect={selectSection}
        />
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
              <Suspense fallback={<PageLoader />}>{renderPage()}</Suspense>
            </div>
          )}
        </main>
      </div>
      {activeOperations.length > 0 && (
        <section
          aria-live="polite"
          aria-label={t("operations.active")}
          className="fixed bottom-4 right-4 z-[80] max-h-[45vh] w-[min(420px,calc(100vw-2rem))] overflow-y-auto rounded-xl border border-[var(--border)] bg-[var(--panel)] p-3 shadow-2xl"
        >
          <div className="mb-2 flex items-center gap-2 text-[11px] font-semibold text-[var(--text)]">
            <LoaderCircle size={13} className="spinner !border-[var(--border)] !border-t-[var(--accent)]" />
            {t("operations.active")} ({activeOperations.length})
          </div>
          <div className="space-y-2">
            {activeOperations.map((operation) => (
              <div key={operation.id} className="rounded-lg border border-[var(--border)] px-2.5 py-2">
                <div className="flex items-center justify-between gap-3">
                  <span className="text-[11px] text-[var(--text)]">{operation.label}</span>
                  {operation.cancellable && (
                    <Button size="sm" variant="secondary" disabled={operation.cancellation_requested} onClick={() => void cancelActiveOperation(operation)}>
                      {operation.cancellation_requested ? t("operations.cancelPending") : t("operations.cancel")}
                    </Button>
                  )}
                </div>
                {operation.progress !== null && (
                  <div className="mt-2 h-1 overflow-hidden rounded bg-[var(--border)]">
                    <div className="h-full bg-[var(--accent)] transition-[width]" style={{ width: `${operation.progress}%` }} />
                  </div>
                )}
              </div>
            ))}
          </div>
        </section>
      )}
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
