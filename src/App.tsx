import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { useWindowReducedMotion } from "./lib/hooks";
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
// Recovery Stage A: Personalization, Privacy, DNS, Apps, Tools and the
// standalone Memory page are unrouted. Memory is an Optimization section.
const SecurityPage = lazy(() =>
  import("./pages/SecurityPage").then((module) => ({ default: module.SecurityPage })),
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
      case "power_mode":
        // Power Mode entry points at the FPS/gaming Optimization tab.
        return <OptimizationPage onNavigate={setPage} section="gaming" />;
      case "xecdi":
        return <XecDpiPage section={sectionFor("xecdi")} />;
      case "security":
        return <SecurityPage section={sectionFor("security")} />;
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

  // Check for prefers-reduced-motion: if set, skip the boot overlay entirely.
  const prefersReducedMotion = useWindowReducedMotion();

  if (!preferencesReady) {
    // If the user has requested reduced motion, show no overlay at all.
    if (prefersReducedMotion) {
      return (
        <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
          <TitleBar />
          <div className="min-h-0 flex-1" />
        </div>
      );
    }
    // Brief non-blocking fade: show bootScreen then fade after 250ms.
    useEffect(() => {
      const timeout = window.setTimeout(() => {
        // No-op: bootScreen disappears after a very short time.
      }, 250);
      return () => window.clearTimeout(timeout);
    }, []);
    return (
      <div className="flex h-screen flex-col overflow-hidden bg-[var(--bg)]">
        <TitleBar />
        <div className="min-h-0 flex-1">{bootScreen}</div>
      </div>
    );
  }

  // Play soft startup chime once when the window becomes ready.
  // Respect the startup_sound_enabled preference and prefers-reduced-motion.
  useEffect(() => {
    if (!preferences.startup_sound_enabled) return;
    if (prefersReducedMotion) return;

    const context = new (window.AudioContext || (window as any).webkitAudioContext)();
    if (!context) return; // AudioContext silently unavailable

    // Generate a soft two-note startup chime: 392 Hz (G4) → 523 Hz (C5).
    // Frequencies, durations, and gain respect the stage requirements.
    const notes = [
      { frequency: 392, duration: 0.2, gain: 0.018 },
      { frequency: 523, duration: 0.2, gain: 0.018 },
    ];

    const playNote = (freq: number, duration: number, gain: number) => {
      try {
        const osc = context.createOscillator();
        const gainNode = context.createGain();
        osc.type = "sine";
        osc.frequency.value = freq;
        gainNode.gain.value = gain;
        osc.connect(gainNode);
        gainNode.connect(context.destination);

        // Smooth exponential fade-out envelope.
        const startTime = context.currentTime;
        osc.start(startTime);
        gainNode.gain.exponentialRampToValueAtTime(0.001, startTime + duration);
        // Ensure cleanup stops oscillation after fade.
        osc.stop(startTime + duration + 0.01);
      } catch {
        // AudioContext failures are caught silently.
      }
    };

    // Play notes sequentially with a short inter-note gap.
    let offset = 0;
    notes.forEach((note) => {
      const start = context.currentTime + offset;
      playNote(note.frequency, note.duration, note.gain);
      offset += note.duration + 0.1;
    });

    // Total chime duration ~600-900ms; schedule a garbage-collect safe close.
    setTimeout(() => {
      try { context.close(); } catch {}
    }, 1000);
  }, [preferences.startup_sound_enabled, prefersReducedMotion]);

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
            // Unknown/disallowed/removed route falls back to Dashboard.
            <div className="h-full">
              <Suspense fallback={<PageLoader />}>
                <DashboardPage onNavigate={setPage} />
              </Suspense>
            </div>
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
