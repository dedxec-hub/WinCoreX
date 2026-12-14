import { useCallback, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import {
  AlertTriangle,
  Check,
  Download,
  ExternalLink,
  LockKeyhole,
  Package,
  RefreshCcw,
  Search,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Store,
  Terminal,
  Wrench,
} from "lucide-react";
import { api, normalizeError } from "../lib/api";
import { useApp } from "../lib/app-context";
import { useI18n } from "../lib/i18n";
import type {
  AppxCategory,
  AppxInventory,
  AppxPackage,
  AppxRemovalResult,
  AppxRestoreState,
  AppxScope,
  WingetUpdate,
  WingetUpdates,
} from "../lib/types";
import { useConfirm } from "../components/ConfirmProvider";
import { useToast } from "../components/ToastProvider";
import { Badge } from "../components/Badges";
import { isFeatureAllowed } from "../lib/profiles";
import { APP_VERSION_LABEL } from "../lib/version";
import {
  Button,
  Card,
  CardHeader,
  EmptyState,
  InlineNotice,
  PageHeader,
} from "../components/ui";
import { cn, formatDate } from "../lib/utils";

type AppsTab = "packages" | "updates";

const categoryTone: Record<
  AppxCategory,
  "neutral" | "accent" | "success" | "warning" | "danger" | "info"
> = {
  system: "danger",
  oem: "warning",
  optional: "accent",
  framework: "neutral",
  unknown: "neutral",
};

const restoreTone: Record<
  AppxRestoreState,
  "neutral" | "accent" | "success" | "warning" | "danger" | "info"
> = {
  restore_available: "success",
  conditional_restore: "info",
  not_restorable: "danger",
};

function packageKey(pkg: AppxPackage): string {
  return pkg.packageFamilyName || pkg.packageFullName || pkg.packageName;
}

function CategoryBadge({ category }: { category: AppxCategory }) {
  const { t } = useI18n();
  return <Badge tone={categoryTone[category]}>{t(`apps.category.${category}`)}</Badge>;
}

function RestoreBadge({ state }: { state: AppxRestoreState }) {
  const { t } = useI18n();
  return <Badge tone={restoreTone[state]}>{t(`apps.restore.${state}`)}</Badge>;
}

function ScopeChips({ pkg }: { pkg: AppxPackage }) {
  const { t } = useI18n();
  return (
    <div className="flex flex-wrap items-center gap-1">
      {pkg.installedCurrentUser && (
        <Badge tone="accent">{t("apps.scope.user")}</Badge>
      )}
      {pkg.installedAllUsers && (
        <Badge tone="info">{t("apps.scope.all_users")}</Badge>
      )}
      {pkg.provisioned && (
        <Badge tone="neutral">{t("apps.scope.provisioned")}</Badge>
      )}
      {pkg.users.length > 0 && (
        <span className="text-[9px] text-[var(--faint)]">
          {pkg.users.length} {t("apps.catalog.otherUsers")}
        </span>
      )}
    </div>
  );
}

function TabButton({
  active,
  icon,
  onClick,
  children,
}: {
  active: boolean;
  icon: ReactNode;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "flex items-center gap-1.5 rounded-[7px] border px-3 py-1.5 text-[11px] font-semibold transition-colors",
        active
          ? "border-[var(--accent-border)] bg-[var(--accent-soft)] text-[var(--accent)]"
          : "border-[var(--border)] bg-[var(--panel)] text-[var(--muted)] hover:text-[var(--text)]",
      )}
    >
      {icon}
      {children}
    </button>
  );
}

export function AppsPage() {
  const { t } = useI18n();
  const [tab, setTab] = useState<AppsTab>("packages");

  return (
    <div className="reveal mx-auto w-full max-w-[1420px]">
      <PageHeader
        eyebrow={t("nav.apps")}
        title={t("apps.title")}
        description={t("apps.subtitle")}
        action={
          <Badge tone="neutral">
            {t("apps.installedVersion")}: {APP_VERSION_LABEL}
          </Badge>
        }
      />

      <div className="mb-4 flex items-center gap-1.5">
        <TabButton
          active={tab === "packages"}
          icon={<Package size={13} />}
          onClick={() => setTab("packages")}
        >
          {t("apps.tab.packages")}
        </TabButton>
        <TabButton
          active={tab === "updates"}
          icon={<Download size={13} />}
          onClick={() => setTab("updates")}
        >
          {t("apps.tab.updates")}
        </TabButton>
      </div>

      {tab === "packages" ? <PackagesSection /> : <UpdatesSection />}
    </div>
  );
}

function PackagesSection() {
  const { t, language } = useI18n();
  const { preferences } = useApp();
  const { confirm } = useConfirm();
  const toast = useToast();
  const profile = preferences.profile;
  const advanced = isFeatureAllowed(profile, "apps.appxAdvanced");

  const [inventory, setInventory] = useState<AppxInventory | null>(null);
  const [loading, setLoading] = useState(true);
  const [scanError, setScanError] = useState("");
  const [search, setSearch] = useState("");
  const [category, setCategory] = useState<"all" | AppxCategory>("all");
  const [scope, setScope] = useState<AppxScope>("user");
  const [selected, setSelected] = useState<string[]>([]);
  const [restorePoint, setRestorePoint] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [removal, setRemoval] = useState<AppxRemovalResult | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setScanError("");
    try {
      const next = await api.appxInventory();
      setInventory(next);
      setSelected([]);
    } catch (error) {
      const normalized = normalizeError(error);
      setScanError(normalized.detail || normalized.message);
      setInventory(null);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const scopeAvailable = useCallback(
    (value: AppxScope) => {
      if (value === "user") return true;
      if (!advanced || !inventory?.isAdmin) return false;
      return value === "all_users"
        ? inventory.allUsersAvailable
        : inventory.provisionedAvailable;
    },
    [advanced, inventory],
  );

  const packages = useMemo(() => {
    const all = inventory?.packages ?? [];
    const scoped = all.filter((pkg) => {
      if (scope === "user") return pkg.installedCurrentUser;
      if (scope === "all_users") return pkg.installedAllUsers;
      return pkg.provisioned;
    });
    const term = search.trim().toLowerCase();
    return scoped.filter((pkg) => {
      if (category !== "all" && pkg.category !== category) return false;
      if (!term) return true;
      return (
        pkg.name.toLowerCase().includes(term) ||
        pkg.packageFamilyName.toLowerCase().includes(term) ||
        pkg.packageName.toLowerCase().includes(term)
      );
    });
  }, [inventory, scope, search, category]);

  const selectedPackages = useMemo(
    () =>
      (inventory?.packages ?? []).filter((pkg) =>
        selected.includes(packageKey(pkg)),
      ),
    [inventory, selected],
  );

  const selectable = packages.filter((pkg) => pkg.removable);

  const toggle = (pkg: AppxPackage) => {
    if (!pkg.removable) return;
    const key = packageKey(pkg);
    setSelected((previous) =>
      previous.includes(key)
        ? previous.filter((value) => value !== key)
        : [...previous, key],
    );
  };

  const toggleAll = () => {
    const keys = selectable.map(packageKey);
    const allSelected =
      keys.length > 0 && keys.every((key) => selected.includes(key));
    setSelected(allSelected ? [] : keys);
  };

  const relaunch = async () => {
    const result = await confirm({
      title: t("apps.inventory.relaunch"),
      description: t("common.adminRequiredText"),
      impact: t("apps.inventory.relaunchImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: false,
      confirmLabel: t("apps.inventory.relaunch"),
    });
    if (!result.confirmed) return;
    try {
      await api.relaunchAsAdmin();
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    }
  };

  const removeSelected = async () => {
    if (selectedPackages.length === 0) return;
    const targets = selectedPackages.map((pkg) => ({
      packageFullName: pkg.packageFullName,
      packageFamilyName: pkg.packageFamilyName,
      packageName: pkg.packageName,
    }));
    const critical = scope !== "user";
    const notRestorable = selectedPackages.filter(
      (pkg) => pkg.restore === "not_restorable",
    ).length;
    const answer = await confirm({
      title: t("apps.remove.confirmTitle"),
      description: t("apps.remove.selectedDesc", {
        count: targets.length,
        scope: t(`apps.scope.${scope}`),
      }),
      impact: `${t("apps.remove.confirmImpact")}${notRestorable ? `\n${t("apps.remove.restoreUnavailable", { count: notRestorable })}` : ""}`,
      risk: critical ? "critical" : "attention",
      backupSupported: false,
      requiresAdmin: critical || restorePoint,
      acknowledgeLabel: critical ? t("apps.remove.criticalAck") : undefined,
      confirmLabel: t("apps.remove.selected"),
    });
    if (!answer.confirmed) return;

    setRemoving(true);
    setRemoval(null);
    try {
      const result = await api.removeAppx(targets, scope, restorePoint);
      setRemoval(result);
      if (result.failedCount === 0) {
        toast.success(
          t("apps.remove.done"),
          `${result.removedCount}/${result.items.length}`,
        );
      } else {
        toast.warning(
          t("apps.remove.partial"),
          `${result.removedCount} / ${result.failedCount}`,
        );
      }
      await load();
    } catch (error) {
      const normalized = normalizeError(error);
      toast.error(t("error.prefix"), normalized.detail || normalized.message);
    } finally {
      setRemoving(false);
    }
  };

  const openStore = async (familyName: string) => {
    try {
      await api.openStoreForPackage(familyName);
    } catch (error) {
      toast.error(t("apps.storeUnavailable"), normalizeError(error).message);
    }
  };

  const notRestorableSelected = selectedPackages.filter(
    (pkg) => pkg.restore === "not_restorable",
  ).length;

  return (
    <div className="space-y-4">
      {advanced && inventory && !inventory.isAdmin && (
        <InlineNotice
          tone="warning"
          icon={<ShieldAlert size={14} />}
          title={t("apps.inventory.adminNotice")}
          action={
            <Button size="sm" variant="secondary" onClick={() => void relaunch()}>
              {t("apps.inventory.relaunch")}
            </Button>
          }
        >
          {t("apps.inventory.adminDesc")}
        </InlineNotice>
      )}

      {inventory && inventory.errors.length > 0 && advanced && (
        <InlineNotice
          tone="warning"
          icon={<AlertTriangle size={14} />}
          title={t("apps.inventory.partial")}
        >
          <ul className="ml-4 list-disc space-y-0.5">
            {inventory.errors.map((error, index) => (
              <li key={index}>{error}</li>
            ))}
          </ul>
        </InlineNotice>
      )}

      <Card>
        <CardHeader
          title={t("apps.inventory.title")}
          description={t("apps.inventory.desc")}
          icon={<Package size={14} />}
          action={
            <Button
              size="sm"
              variant="secondary"
              icon={<RefreshCcw size={12} />}
              loading={loading}
              onClick={() => void load()}
            >
              {t("apps.reload")}
            </Button>
          }
        />
        <div className="flex flex-wrap items-center gap-2 border-b border-[var(--border)] p-3">
          <label className="relative min-w-[200px] flex-1">
            <Search
              size={12}
              className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-[var(--faint)]"
            />
            <input
              className="input !py-1.5 pl-8 text-[11px]"
              value={search}
              placeholder={t("apps.inventory.search")}
              onChange={(event) => setSearch(event.target.value)}
            />
          </label>
          <select
            className="input !w-auto !py-1.5 text-[11px]"
            value={category}
            onChange={(event) =>
              setCategory(event.target.value as "all" | AppxCategory)
            }
          >
            <option value="all">{t("apps.category.all")}</option>
            <option value="system">{t("apps.category.system")}</option>
            <option value="oem">{t("apps.category.oem")}</option>
            <option value="optional">{t("apps.category.optional")}</option>
            <option value="framework">{t("apps.category.framework")}</option>
            <option value="unknown">{t("apps.category.unknown")}</option>
          </select>
          {advanced && (
            <select
              className="input !w-auto !py-1.5 text-[11px]"
              value={scope}
              onChange={(event) => {
                setScope(event.target.value as AppxScope);
                setSelected([]);
              }}
            >
              <option value="user">{t("apps.scope.user")}</option>
              <option value="all_users" disabled={!scopeAvailable("all_users")}>
                {t("apps.scope.all_users")}
              </option>
              <option
                value="provisioned"
                disabled={!scopeAvailable("provisioned")}
              >
                {t("apps.scope.provisioned")}
              </option>
            </select>
          )}
          {selectable.length > 0 && (
            <button
              type="button"
              className="text-[10px] text-[var(--accent)]"
              onClick={toggleAll}
            >
              {t("opt.selectAll")}
            </button>
          )}
          {inventory && (
            <span className="text-[9.5px] text-[var(--faint)]">
              {t("apps.inventory.scanned")}:{" "}
              {formatDate(inventory.scannedAt, language)}
            </span>
          )}
        </div>

        {loading && !inventory ? (
          <div className="space-y-2 p-3">
            <div className="skeleton h-12 w-full" />
            <div className="skeleton h-12 w-full" />
            <div className="skeleton h-12 w-full" />
          </div>
        ) : scanError ? (
          <div className="p-3">
            <InlineNotice
              tone="danger"
              icon={<AlertTriangle size={14} />}
              title={t("apps.inventory.scanFailed")}
              action={
                <Button size="sm" variant="secondary" onClick={() => void load()}>
                  {t("apps.reload")}
                </Button>
              }
            >
              {scanError}
            </InlineNotice>
          </div>
        ) : packages.length === 0 ? (
          <EmptyState
            icon={<Package size={18} />}
            title={t("apps.inventory.empty")}
            description={t("apps.inventory.emptyDesc")}
            action={
              <Button size="sm" variant="secondary" onClick={() => void load()}>
                {t("apps.reload")}
              </Button>
            }
          />
        ) : (
          <div className="max-h-[560px] divide-y divide-[var(--border)] overflow-auto">
            {packages.map((pkg) => {
              const key = packageKey(pkg);
              const checked = selected.includes(key);
              return (
                <div
                  key={key}
                  className={cn(
                    "flex items-start gap-3 px-3 py-3 transition-colors",
                    pkg.removable
                      ? "cursor-pointer hover:bg-[var(--bg-elevated)]"
                      : "opacity-80",
                  )}
                  onClick={() => toggle(pkg)}
                >
                  <span
                    className={cn(
                      "mt-0.5 grid h-4 w-4 flex-none place-items-center rounded-[4px] border",
                      checked
                        ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                        : "border-[var(--border-strong)]",
                      !pkg.removable && "opacity-40",
                    )}
                  >
                    {checked && <Check size={10} strokeWidth={3} />}
                  </span>
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-[12px] font-semibold text-[var(--text)]">
                        {pkg.name}
                      </span>
                      <CategoryBadge category={pkg.category} />
                      <RestoreBadge state={pkg.restore} />
                      {!pkg.removable && (
                        <Badge tone="warning">
                          <LockKeyhole size={9} /> {t("apps.remove.protected")}
                        </Badge>
                      )}
                    </div>
                    <div
                      className="mt-0.5 truncate text-[9.5px] text-[var(--faint)]"
                      title={pkg.packageFullName || pkg.packageFamilyName}
                    >
                      {pkg.packageFamilyName || pkg.packageName}
                    </div>
                    <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1">
                      <ScopeChips pkg={pkg} />
                      {advanced && (
                        <span className="text-[9px] text-[var(--faint)]">
                          {[pkg.publisher, pkg.version, pkg.architecture]
                            .filter(Boolean)
                            .join(" · ")}
                        </span>
                      )}
                    </div>
                    {!pkg.removable && pkg.protectedReason && (
                      <div className="mt-1 text-[10px] text-[var(--warning)]">
                        {pkg.protectedReason}
                      </div>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </Card>

      {selectedPackages.length > 0 && (
        <Card>
          <CardHeader
            title={t("apps.preview.title")}
            description={t("apps.preview.desc", {
              count: selectedPackages.length,
            })}
            icon={<ShieldAlert size={14} />}
          />
          <div className="space-y-3 p-4">
            <div className="flex flex-wrap items-center gap-2 text-[11px]">
              <span className="text-[var(--muted)]">
                {t("apps.preview.scope")}:
              </span>
              <Badge tone="accent">{t(`apps.scope.${scope}`)}</Badge>
              {restorePoint && (
                <Badge tone="success">{t("apps.preview.restorePoint")}</Badge>
              )}
            </div>
            <div className="max-h-[240px] space-y-1 overflow-auto rounded-[8px] border border-[var(--border)] bg-[var(--bg-elevated)] p-2">
              {selectedPackages.map((pkg) => (
                <div
                  key={packageKey(pkg)}
                  className="flex items-center justify-between gap-2 px-1 py-1"
                >
                  <span
                    className="min-w-0 truncate text-[11px] text-[var(--text-soft)]"
                    title={pkg.packageFamilyName}
                  >
                    {pkg.name}
                  </span>
                  <RestoreBadge state={pkg.restore} />
                </div>
              ))}
            </div>
            <label className="flex items-start gap-2 text-[10.5px] leading-relaxed text-[var(--muted)]">
              <input
                type="checkbox"
                className="checkbox mt-0.5"
                checked={restorePoint}
                onChange={(event) => setRestorePoint(event.target.checked)}
              />
              <span>{t("apps.preview.restorePointHint")}</span>
            </label>
            {notRestorableSelected > 0 && (
              <InlineNotice tone="warning" icon={<AlertTriangle size={13} />}>
                {t("apps.preview.restoreUnavailable", {
                  count: notRestorableSelected,
                })}
              </InlineNotice>
            )}
            <div className="flex items-center justify-end gap-2">
              <Button
                size="sm"
                variant="secondary"
                onClick={() => setSelected([])}
                disabled={removing}
              >
                {t("common.clear")}
              </Button>
              <Button
                size="sm"
                variant={scope === "user" ? "primary" : "danger"}
                icon={<Package size={13} />}
                loading={removing}
                onClick={() => void removeSelected()}
              >
                {t("apps.remove.selected")}
              </Button>
            </div>
          </div>
        </Card>
      )}

      {removal && (
        <Card>
          <CardHeader
            title={t("apps.result.title")}
            description={`${removal.removedCount} ${t("apps.result.removed")} · ${removal.failedCount} ${t("apps.result.failed")}`}
            icon={<ShieldCheck size={14} />}
          />
          <div className="divide-y divide-[var(--border)]">
            {removal.items.map((item) => {
              const ok = item.success && item.verified;
              return (
                <div
                  key={item.packageFullName || item.packageFamilyName}
                  className="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5"
                >
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="truncate text-[11.5px] font-semibold text-[var(--text)]">
                        {item.name}
                      </span>
                      <Badge tone={ok ? "success" : "danger"}>
                        {ok ? t("apps.result.removed") : t("apps.result.failed")}
                      </Badge>
                      {item.success && !item.verified && (
                        <Badge tone="warning">
                          {t("apps.result.notVerified")}
                        </Badge>
                      )}
                      <RestoreBadge state={item.restore} />
                    </div>
                    {item.error && (
                      <div className="mt-0.5 text-[10px] text-[var(--danger)]">
                        {item.error}
                      </div>
                    )}
                  </div>
                  {item.restore === "restore_available" && (
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<Store size={12} />}
                      onClick={() => void openStore(item.packageFamilyName)}
                    >
                      {t("apps.openStore")}
                    </Button>
                  )}
                </div>
              );
            })}
          </div>
        </Card>
      )}
    </div>
  );
}

function UpdatesSection() {
  const { t, language } = useI18n();
  const { preferences } = useApp();
  const { confirm } = useConfirm();
  const profile = preferences.profile;
  const toast = useToast();
  const [updates, setUpdates] = useState<WingetUpdates | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [checking, setChecking] = useState(false);
  const [upgrading, setUpgrading] = useState(false);
  const [toolBusy, setToolBusy] = useState<string | null>(null);
  const showExternal = isFeatureAllowed(profile, "apps.externalTools");

  useEffect(() => {
    let active = true;
    api
      .wingetUpdates()
      .then((result) => {
        if (!active) return;
        setUpdates(result);
        setSelected(result.updates.map((item) => item.id));
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);

  const check = async () => {
    setChecking(true);
    try {
      const result = await api.wingetUpdates();
      setUpdates(result);
      setSelected(result.updates.map((item) => item.id));
      if (result.error) {
        toast.warning(t("common.warning"), result.error);
      } else if (result.updates.length === 0) {
        toast.info(t("apps.noUpdates"));
      } else {
        toast.success(
          t("apps.updatesFound", { count: result.updates.length }),
        );
      }
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setChecking(false);
    }
  };

  const upgrade = async (ids: string[]) => {
    if (ids.length === 0) return;
    const result = await confirm({
      title: t("apps.upgradeSelected"),
      description: t("apps.updatesFound", { count: ids.length }),
      impact: t("apps.updateImpact"),
      risk: "attention",
      backupSupported: false,
      requiresAdmin: true,
      confirmLabel: t("apps.upgradeSelected"),
    });
    if (!result.confirmed) return;
    setUpgrading(true);
    try {
      await api.wingetUpgrade(ids);
      toast.success(t("apps.upgradeSelected"), t("common.success"));
      const checked = await api.wingetUpdates();
      setUpdates(checked);
      setSelected(checked.updates.map((item) => item.id));
    } catch (error) {
      toast.error(t("error.prefix"), normalizeError(error).message);
    } finally {
      setUpgrading(false);
    }
  };

  const launchExternal = async (id: "revo" | "winutil") => {
    const title = id === "revo" ? t("apps.revo") : t("apps.winutil");
    const description =
      id === "revo" ? t("apps.revoDesc") : t("apps.winutilDesc");
    const result = await confirm({
      title,
      description,
      impact: t("apps.externalImpact"),
      risk: "critical",
      backupSupported: false,
      requiresAdmin: false,
      acknowledgeLabel:
        id === "winutil"
          ? `${t("apps.externalWarning")} ${t("apps.consentExternal")}`
          : t("apps.consentExternal"),
      confirmLabel: t("apps.download"),
    });
    if (!result.confirmed) return;
    setToolBusy(id);
    try {
      await api.externalTool(id);
      toast.success(t("apps.launched"), title);
    } catch (error) {
      const normalized = normalizeError(error);
      const message =
        normalized.code === "hash_mismatch"
          ? t("apps.hashMismatch")
          : normalized.code === "verification_unavailable"
            ? t("apps.verificationUnavailable")
            : normalized.message;
      toast.error(t("error.prefix"), message);
    } finally {
      setToolBusy(null);
    }
  };

  const toggle = (id: string) => {
    setSelected((previous) =>
      previous.includes(id)
        ? previous.filter((value) => value !== id)
        : [...previous, id],
    );
  };

  return (
    <div className="grid grid-cols-12 gap-4">
      <Card className="col-span-8">
        <CardHeader
          title={t("apps.updates")}
          description={t("apps.updatesDesc")}
          icon={<Package size={14} />}
          action={
            <Button
              size="sm"
              variant="secondary"
              icon={<RefreshCcw size={12} />}
              loading={checking}
              onClick={() => void check()}
            >
              {t("apps.checkUpdates")}
            </Button>
          }
        />
        <div className="p-3">
          {!updates && !checking ? (
            <EmptyState
              icon={<Package size={18} />}
              title={t("apps.checkUpdates")}
              description={t("apps.updatesDesc")}
              action={
                <Button
                  size="sm"
                  variant="primary"
                  icon={<RefreshCcw size={12} />}
                  onClick={() => void check()}
                >
                  {t("apps.checkUpdates")}
                </Button>
              }
            />
          ) : checking ? (
            <div className="space-y-2 p-1">
              <div className="skeleton h-10 w-full" />
              <div className="skeleton h-10 w-full" />
              <div className="skeleton h-10 w-full" />
            </div>
          ) : updates?.error ? (
            <InlineNotice
              tone="warning"
              icon={<AlertTriangle size={14} />}
              title={t("error.prefix")}
            >
              {updates.error}
            </InlineNotice>
          ) : updates && updates.updates.length === 0 ? (
            <EmptyState
              icon={<ShieldCheck size={18} />}
              title={t("apps.noUpdates")}
              description={
                updates.checked_at
                  ? `${t("dashboard.smartLast")}: ${formatDate(updates.checked_at, language)}`
                  : undefined
              }
            />
          ) : (
            <>
              <div className="mb-2 flex items-center justify-between">
                <div className="flex items-center gap-2 text-[10.5px] text-[var(--muted)]">
                  <ShieldCheck size={12} className="text-[var(--success)]" />
                  {t("apps.updatesFound", {
                    count: updates?.updates.length ?? 0,
                  })}
                </div>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    className="text-[10px] text-[var(--accent)]"
                    onClick={() =>
                      setSelected(
                        updates?.updates.map((item) => item.id) ?? [],
                      )
                    }
                  >
                    {t("opt.selectAll")}
                  </button>
                  <Button
                    size="sm"
                    variant="primary"
                    icon={<Download size={12} />}
                    disabled={selected.length === 0}
                    loading={upgrading}
                    onClick={() => void upgrade(selected)}
                  >
                    {t("apps.upgradeSelected")}
                  </Button>
                </div>
              </div>
              <div className="table-shell">
                <table>
                  <thead>
                    <tr>
                      <th className="w-8" />
                      <th>{t("common.actions")}</th>
                      <th>{t("apps.current")}</th>
                      <th>{t("apps.available")}</th>
                      <th>{t("apps.source")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {updates?.updates.map((item: WingetUpdate) => {
                      const checked = selected.includes(item.id);
                      return (
                        <tr
                          key={item.id}
                          className="cursor-pointer"
                          onClick={() => toggle(item.id)}
                        >
                          <td>
                            <span
                              className={cn(
                                "grid h-4 w-4 place-items-center rounded-[4px] border",
                                checked
                                  ? "border-[var(--accent)] bg-[var(--accent)] text-[#041312]"
                                  : "border-[var(--border-strong)]",
                              )}
                            >
                              {checked && <Check size={9} strokeWidth={3} />}
                            </span>
                          </td>
                          <td>
                            <div className="font-medium !text-[var(--text)]">
                              {item.name}
                            </div>
                            <div className="text-[9px] text-[var(--faint)]">
                              {item.id}
                            </div>
                          </td>
                          <td className="numeric">{item.current}</td>
                          <td className="numeric !font-semibold !text-[var(--accent)]">
                            {item.available}
                          </td>
                          <td>{item.source}</td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
              <div className="mt-3 flex items-center justify-between">
                <div className="text-[9.5px] text-[var(--faint)]">
                  {updates?.checked_at
                    ? `${t("dashboard.smartLast")}: ${formatDate(updates.checked_at, language)}`
                    : ""}
                </div>
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<Download size={12} />}
                  loading={upgrading}
                  onClick={() =>
                    void upgrade(updates?.updates.map((item) => item.id) ?? [])
                  }
                >
                  {t("apps.upgradeAll")}
                </Button>
              </div>
            </>
          )}
        </div>
      </Card>

      <div className="col-span-4 space-y-4">
        {showExternal && (
          <>
            <Card>
              <CardHeader
                title={t("apps.external")}
                description={t("apps.externalDesc")}
                icon={<Wrench size={14} />}
              />
              <div className="space-y-2 p-3">
                <ExternalTool
                  title={t("apps.revo")}
                  description={t("apps.revoDesc")}
                  icon={<Wrench size={15} />}
                  source="revouninstaller.com"
                  loading={toolBusy === "revo"}
                  onClick={() => void launchExternal("revo")}
                />
                <ExternalTool
                  title={t("apps.winutil")}
                  description={t("apps.winutilDesc")}
                  icon={<Terminal size={15} />}
                  source="github.com/ChrisTitusTech/winutil"
                  loading={toolBusy === "winutil"}
                  onClick={() => void launchExternal("winutil")}
                />
              </div>
            </Card>

            <Card className="p-3.5">
              <div className="flex items-start gap-2.5">
                <div className="grid h-8 w-8 flex-none place-items-center rounded-[8px] bg-[var(--warning-soft)] text-[var(--warning)]">
                  <ShieldAlert size={15} />
                </div>
                <div>
                  <div className="text-[11.5px] font-semibold text-[var(--text)]">
                    {t("apps.external")}
                  </div>
                  <div className="mt-1 text-[10px] leading-[1.55] text-[var(--muted)]">
                    {t("apps.externalWarning")}
                  </div>
                </div>
              </div>
            </Card>
          </>
        )}

        <Card className="p-3.5">
          <div className="section-label mb-2">{t("apps.distribution")}</div>
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-[var(--muted)]">
              {t("apps.installedVersion")}
            </span>
            <span className="numeric font-semibold">{APP_VERSION_LABEL}</span>
          </div>
          <div className="mt-2 flex items-center justify-between text-[11px]">
            <span className="text-[var(--muted)]">{t("common.status")}</span>
            <span className="flex items-center gap-1.5 text-[var(--success)]">
              <Sparkles size={11} />
              {t("apps.installed")}
            </span>
          </div>
        </Card>
      </div>
    </div>
  );
}

function ExternalTool({
  title,
  description,
  icon,
  source,
  loading,
  onClick,
}: {
  title: string;
  description: string;
  icon: ReactNode;
  source: string;
  loading: boolean;
  onClick: () => void;
}) {
  const { t } = useI18n();
  return (
    <div className="rounded-[9px] border border-[var(--border)] bg-[var(--bg-elevated)] p-3">
      <div className="flex items-start gap-2.5">
        <div className="grid h-8 w-8 flex-none place-items-center rounded-[8px] border border-[var(--border)] bg-[var(--panel)] text-[var(--accent)]">
          {icon}
        </div>
        <div className="min-w-0 flex-1">
          <div className="text-[11.5px] font-semibold text-[var(--text)]">
            {title}
          </div>
          <div className="mt-0.5 text-[10px] leading-[1.5] text-[var(--muted)]">
            {description}
          </div>
          <div className="mt-1.5 flex items-center gap-1 text-[9px] text-[var(--faint)]">
            <ExternalLink size={9} />
            {t("apps.officialSource")}: {source}
          </div>
        </div>
      </div>
      <Button
        size="sm"
        variant="secondary"
        className="mt-2.5 w-full"
        icon={<Download size={12} />}
        loading={loading}
        onClick={onClick}
      >
        {loading ? t("apps.downloading") : t("apps.download")}
      </Button>
    </div>
  );
}
