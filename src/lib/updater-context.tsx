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
import type { Update } from "@tauri-apps/plugin-updater";
import { api, normalizeError } from "./api";
import { useApp } from "./app-context";
import { useI18n } from "./i18n";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import type { UpdaterConfig } from "./types";
import {
  RELEASES_PAGE_URL,
  checkForUpdate,
  checkPortableRelease,
  classifyUpdaterError,
  downloadAndInstallUpdate,
  isNewerVersion,
  relaunchApp,
  type DownloadProgress,
  type PortableRelease,
  type UpdaterError,
} from "./updater";

export type UpdatePhase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "installing"
  | "restarting"
  | "upToDate"
  | "error";

export interface UpdateInfo {
  currentVersion: string;
  version: string;
  date?: string;
  body?: string;
}

interface UpdaterContextValue {
  config: UpdaterConfig | null;
  phase: UpdatePhase;
  availableUpdate: Update | null;
  updateInfo: UpdateInfo | null;
  portableRelease: PortableRelease | null;
  progress: DownloadProgress;
  error: UpdaterError | null;
  currentVersion: string;
  isPortable: boolean;
  busy: boolean;
  notificationOpen: boolean;
  checkUpdate: (options?: { silent?: boolean }) => Promise<void>;
  installUpdate: () => Promise<void>;
  openReleasePage: () => Promise<void>;
  openPortableDownload: () => Promise<void>;
  dismissNotification: () => void;
}

const UpdaterContext = createContext<UpdaterContextValue | null>(null);

export function UpdaterProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const { preferences, preferencesReady, snapshot, updatePreferences } =
    useApp();
  const { confirm } = useConfirm();
  const toast = useToast();

  const [config, setConfig] = useState<UpdaterConfig | null>(null);
  const [phase, setPhase] = useState<UpdatePhase>("idle");
  const [availableUpdate, setAvailableUpdate] = useState<Update | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [portableRelease, setPortableRelease] =
    useState<PortableRelease | null>(null);
  const [progress, setProgress] = useState<DownloadProgress>({
    downloaded: 0,
    total: null,
    percent: null,
  });
  const [error, setError] = useState<UpdaterError | null>(null);
  const [notificationOpen, setNotificationOpen] = useState(false);

  const activeUpdate = useRef<Update | null>(null);
  const checking = useRef(false);
  const autoCheckStarted = useRef(false);
  const autoCheckTimer = useRef<number | null>(null);

  const isPortable = snapshot?.is_portable === true;
  const currentVersion =
    config?.current_version || snapshot?.app_version || "0.0.0";
  const busy =
    phase === "checking" ||
    phase === "downloading" ||
    phase === "installing" ||
    phase === "restarting";

  useEffect(() => {
    let cancelled = false;
    void api
      .updaterConfig()
      .then((next) => {
        if (!cancelled) setConfig(next);
      })
      .catch(() => {
        if (!cancelled) {
          setConfig({
            configured: false,
            secure: false,
            current_version: "",
            endpoints: [],
          });
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    return () => {
      const current = activeUpdate.current;
      activeUpdate.current = null;
      if (current) void current.close().catch(() => {});
    };
  }, []);

  const recordCheck = useCallback(
    async (
      result: "up_to_date" | "available" | "error",
      version: string,
    ) => {
      try {
        await updatePreferences({
          last_update_check: new Date().toISOString(),
          last_update_result: result,
          last_update_version: version,
        });
      } catch {
        // A failed preference write must never break the update flow.
      }
    },
    [updatePreferences],
  );

  const closeActiveUpdate = useCallback(async () => {
    const current = activeUpdate.current;
    activeUpdate.current = null;
    setAvailableUpdate(null);
    if (current) await current.close().catch(() => {});
  }, []);

  const checkPortable = useCallback(
    async (silent: boolean) => {
      if (checking.current) return;
      checking.current = true;
      setNotificationOpen(false);
      setPhase("checking");
      setError(null);
      setProgress({ downloaded: 0, total: null, percent: null });
      try {
        const release = await checkPortableRelease();
        if (!release) {
          setPhase("upToDate");
          setUpdateInfo(null);
          await recordCheck("up_to_date", "");
          if (!silent) toast.success(t("settings.upToDate"));
          return;
        }
        setPortableRelease(release);
        const newer = isNewerVersion(release.version, currentVersion);
        if (newer) {
          setUpdateInfo({
            currentVersion,
            version: release.version,
            date: release.publishedAt,
            body: release.body,
          });
          setPhase("available");
          await recordCheck("available", release.version);
          if (!silent) {
            toast.info(
              t("settings.updateAvailable", { version: release.version }),
            );
          }
        } else {
          setUpdateInfo(null);
          setPhase("upToDate");
          await recordCheck("up_to_date", "");
          if (!silent) toast.success(t("settings.upToDate"));
        }
      } catch (raw) {
        const classified = classifyUpdaterError(raw);
        setError(classified);
        setPhase("error");
        await recordCheck("error", "");
        if (!silent) {
          toast.warning(t("settings.updateCheckFailed"), classified.message);
        }
      } finally {
        checking.current = false;
      }
    },
    [currentVersion, recordCheck, t, toast],
  );

  const checkUpdate = useCallback(
    async (options?: { silent?: boolean }) => {
      const silent = options?.silent === true;
      if (isPortable) {
        await checkPortable(silent);
        return;
      }
      if (checking.current) return;
      checking.current = true;
      try {
        let activeConfig = config;
        if (!activeConfig) {
          try {
            activeConfig = await api.updaterConfig();
            setConfig(activeConfig);
          } catch (raw) {
            const message = normalizeError(raw).message;
            setError({ kind: "config", message });
            setPhase("error");
            await recordCheck("error", "");
            if (!silent) toast.warning(t("settings.updateError.config"), message);
            return;
          }
        }

        if (!activeConfig) {
          return;
        }

        if (!activeConfig.configured) {
          const message = t("settings.updateUnconfigured");
          setError({ kind: "config", message });
          setPhase("error");
          await recordCheck("error", "");
          if (!silent) toast.warning(t("settings.updateError.config"), message);
          return;
        }
        if (!activeConfig.secure) {
          const message = t("settings.updateError.insecureEndpoint");
          setError({ kind: "config", message });
          setPhase("error");
          await recordCheck("error", "");
          if (!silent) toast.warning(t("settings.updateError.config"), message);
          return;
        }

        await closeActiveUpdate();
        setUpdateInfo(null);
        setError(null);
        setProgress({ downloaded: 0, total: null, percent: null });
        setNotificationOpen(false);
        setPhase("checking");

        const update = await checkForUpdate();
        if (!update) {
          setPhase("upToDate");
          setNotificationOpen(false);
          await recordCheck("up_to_date", "");
          if (!silent) toast.success(t("settings.upToDate"));
          return;
        }

        activeUpdate.current = update;
        setAvailableUpdate(update);
        setUpdateInfo({
          currentVersion: update.currentVersion,
          version: update.version,
          date: update.date,
          body: update.body,
        });
        setPhase("available");
        setNotificationOpen(true);
        await recordCheck("available", update.version);
        if (!silent) {
          toast.info(t("settings.updateAvailable", { version: update.version }));
        }
      } catch (raw) {
        const classified = classifyUpdaterError(raw);
        setError(classified);
        setPhase("error");
        await recordCheck("error", "");
        if (!silent) {
          toast.warning(t("settings.updateCheckFailed"), classified.message);
        }
      } finally {
        checking.current = false;
      }
    },
    [
      checkPortable,
      closeActiveUpdate,
      config,
      isPortable,
      recordCheck,
      t,
      toast,
    ],
  );

  const checkUpdateRef = useRef(checkUpdate);
  useEffect(() => {
    checkUpdateRef.current = checkUpdate;
  }, [checkUpdate]);

  useEffect(() => {
    if (!preferencesReady || snapshot === null || autoCheckStarted.current) {
      return;
    }
    // Wait for the first-launch profile selection before making network calls.
    if (!preferences.profile) return;
    autoCheckStarted.current = true;
    if (isPortable || !preferences.auto_update_check) return;
    autoCheckTimer.current = window.setTimeout(() => {
      autoCheckTimer.current = null;
      void checkUpdateRef.current({ silent: true });
    }, 3500);
  }, [
    preferences.auto_update_check,
    preferences.profile,
    preferencesReady,
    isPortable,
    snapshot,
  ]);

  useEffect(() => {
    if (preferences.auto_update_check || autoCheckTimer.current === null) {
      return;
    }
    window.clearTimeout(autoCheckTimer.current);
    autoCheckTimer.current = null;
  }, [preferences.auto_update_check]);

  useEffect(() => {
    return () => {
      if (autoCheckTimer.current !== null) {
        window.clearTimeout(autoCheckTimer.current);
        autoCheckTimer.current = null;
      }
    };
  }, []);

  const installUpdate = useCallback(async () => {
    if (isPortable || !availableUpdate || busy) return;
    const version = updateInfo?.version ?? availableUpdate.version;
    const result = await confirm({
      title: t("settings.updateConfirmTitle", { version }),
      description: t("settings.updateConfirmDesc"),
      impact: t("settings.updateConfirmImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: false,
      confirmLabel: t("settings.installUpdate"),
    });
    if (!result.confirmed) return;

    setNotificationOpen(false);
    setError(null);
    setProgress({ downloaded: 0, total: null, percent: null });
    setPhase("downloading");

    try {
      await downloadAndInstallUpdate(availableUpdate, (event) => {
        if (event.event === "Started") {
          const total = event.data.contentLength ?? null;
          setProgress({ downloaded: 0, total, percent: total ? 0 : null });
          setPhase("downloading");
        } else if (event.event === "Progress") {
          setProgress((previous) => {
            const downloaded = previous.downloaded + event.data.chunkLength;
            const total = previous.total;
            const percent =
              total && total > 0
                ? Math.min(100, Math.round((downloaded / total) * 100))
                : null;
            return { downloaded, total, percent };
          });
        } else {
          setPhase("installing");
        }
      });

      // Windows exits the app while the installer runs. On other platforms the
      // install completes first and the app is relaunched explicitly.
      setPhase("restarting");
      try {
        await relaunchApp();
      } catch {
        setPhase("error");
        setError({
          kind: "generic",
          message: t("settings.restartFailed"),
        });
        toast.error(t("settings.updateError.generic"), t("settings.restartFailed"));
      }
    } catch (raw) {
      const classified = classifyUpdaterError(raw);
      setError(classified);
      setPhase("error");
      // The Tauri updater verifies the signature before installing. A rejection
      // here means nothing was installed; release the resource for a clean retry.
      await closeActiveUpdate();
      toast.error(
        t(`settings.updateError.${classified.kind}`),
        classified.message,
      );
    }
  }, [availableUpdate, busy, closeActiveUpdate, confirm, isPortable, t, toast, updateInfo]);

  const openReleasePage = useCallback(async () => {
    const url = isPortable
      ? portableRelease?.pageUrl ?? RELEASES_PAGE_URL
      : RELEASES_PAGE_URL;
    try {
      await api.openExternalUrl(url);
    } catch (raw) {
      toast.error(t("settings.updateError.generic"), normalizeError(raw).message);
    }
  }, [isPortable, portableRelease, t, toast]);

  const openPortableDownload = useCallback(async () => {
    const url = portableRelease?.downloadUrl ?? RELEASES_PAGE_URL;
    try {
      await api.openExternalUrl(url);
    } catch (raw) {
      toast.error(t("settings.updateError.generic"), normalizeError(raw).message);
    }
  }, [portableRelease, t, toast]);

  const dismissNotification = useCallback(() => {
    setNotificationOpen(false);
  }, []);

  const value = useMemo<UpdaterContextValue>(
    () => ({
      config,
      phase,
      availableUpdate,
      updateInfo,
      portableRelease,
      progress,
      error,
      currentVersion,
      isPortable,
      busy,
      notificationOpen,
      checkUpdate,
      installUpdate,
      openReleasePage,
      openPortableDownload,
      dismissNotification,
    }),
    [
      config,
      phase,
      availableUpdate,
      updateInfo,
      portableRelease,
      progress,
      error,
      currentVersion,
      isPortable,
      busy,
      notificationOpen,
      checkUpdate,
      installUpdate,
      openReleasePage,
      openPortableDownload,
      dismissNotification,
    ],
  );

  return (
    <UpdaterContext.Provider value={value}>{children}</UpdaterContext.Provider>
  );
}

export function useUpdater() {
  const value = useContext(UpdaterContext);
  if (!value) throw new Error("useUpdater must be used inside UpdaterProvider");
  return value;
}
