import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { useTranslation } from "react-i18next";
import i18n, {
  LANGUAGE_LABELS,
  normalizeLanguage,
  SUPPORTED_LANGUAGES,
} from "./i18n";
import CacheHitRateChart from "./components/CacheHitRateChart";
import ChangelogModal from "./components/ChangelogModal";
import ExcelExport from "./components/ExcelExport";
import Icon from "./components/Icon";
import KpiCards from "./components/KpiCards";
import ModelBreakdown from "./components/ModelBreakdown";
import PerformanceChart from "./components/PerformanceChart";
import SettingsModal from "./components/SettingsModal";
import TokenUsageChart from "./components/TokenUsageChart";
import UpdateBanner, { type UpdateStatus } from "./components/UpdateBanner";
import type {
  AnalyticsFilter,
  AnalyticsReport,
  AppSettings,
  DateRangePreset,
  AgentId,
  AgentPaths,
} from "./types/analytics";
import AgentBreakdown from "./components/AgentBreakdown";
import { agentNames } from "./types/analytics";
import { computeDateRange, formatLocalDate } from "./utils/format";

const RANGE_PRESETS: Array<{ id: DateRangePreset; labelKey: string }> = [
  { id: "7d", labelKey: "range.d7" },
  { id: "30d", labelKey: "range.d30" },
  { id: "90d", labelKey: "range.d90" },
  { id: "all", labelKey: "range.all" },
  { id: "custom", labelKey: "range.custom" },
];

/** Applies the UI language at startup and mirrors it to the tray menu. */
function syncAppLanguage(stored: string | null | undefined): void {
  const target = stored
    ? normalizeLanguage(stored)
    : normalizeLanguage(i18n.resolvedLanguage ?? i18n.language);
  void i18n.changeLanguage(target);
  if ("__TAURI_INTERNALS__" in window) {
    invoke("set_tray_language", { language: target }).catch(() => {});
  }
}

const SELECT_CLASS =
  "rounded-lg border border-slate-800 bg-slate-900 px-2 py-1.5 text-xs text-slate-200 focus:border-amber-400 focus:outline-none";
const DATE_INPUT_CLASS =
  "rounded-lg border border-slate-800 bg-slate-900 px-2 py-1 text-xs text-slate-200 focus:border-amber-400 focus:outline-none";
const ICON_BUTTON_CLASS =
  "rounded-lg border border-slate-800 bg-slate-900 p-2 text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50";

function LoadingSkeleton() {
  const { t } = useTranslation();
  return (
    <div
      className="space-y-4"
      aria-busy="true"
      aria-label={t("state.loadingAnalytics")}
    >
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-6">
        {Array.from({ length: 12 }, (_, i) => (
          <div
            key={i}
            className="h-24 animate-pulse rounded-xl border border-slate-800 bg-slate-900"
          />
        ))}
      </div>
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="h-80 animate-pulse rounded-xl border border-slate-800 bg-slate-900" />
        <div className="h-80 animate-pulse rounded-xl border border-slate-800 bg-slate-900" />
      </div>
    </div>
  );
}

function NoDataSourceState({ onOpenSettings }: { onOpenSettings: () => void }) {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-slate-800 bg-slate-900 px-6 py-16 text-center">
      <Icon name="database_off" size={40} className="text-slate-600" />
      <p className="text-base font-medium text-slate-200">
        {t("agents.missing")}
      </p>
      <p className="max-w-md text-sm text-slate-500">{t("agents.pathHint")}</p>
      <button
        type="button"
        onClick={onOpenSettings}
        className="mt-2 flex items-center gap-1.5 rounded-lg bg-amber-400 px-4 py-2 text-sm font-medium text-slate-950 hover:bg-amber-300"
      >
        <Icon name="settings" size={16} />
        {t("state.openSettings")}
      </button>
    </div>
  );
}

function NoRecordsState() {
  const { t } = useTranslation();
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-slate-800 bg-slate-900 px-6 py-16 text-center">
      <Icon name="search_off" size={40} className="text-slate-600" />
      <p className="text-base font-medium text-slate-200">
        {t("state.noRecordsTitle")}
      </p>
      <p className="max-w-md text-sm text-slate-500">
        {t("state.noRecordsHint")}
      </p>
    </div>
  );
}

export default function App() {
  const { t } = useTranslation();
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [savingPreference, setSavingPreference] = useState(false);
  const [themeError, setThemeError] = useState<string | null>(null);
  const [report, setReport] = useState<AnalyticsReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [dateRange, setDateRange] = useState<DateRangePreset>("30d");
  const [customStart, setCustomStart] = useState(() =>
    formatLocalDate(new Date()),
  );
  const [customEnd, setCustomEnd] = useState(() => formatLocalDate(new Date()));
  const [selectedAgent, setSelectedAgent] = useState<AgentId | null>(null);
  const [selectedModel, setSelectedModel] = useState("");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [changelogOpen, setChangelogOpen] = useState(false);
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);
  const [warningsOpen, setWarningsOpen] = useState(true);
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>("idle");
  const [availableUpdate, setAvailableUpdate] = useState<Update | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<number | null>(null);
  const [bannerDismissed, setBannerDismissed] = useState(false);
  const theme = settings?.theme ?? "dark";
  const themeAction = t(
    theme === "dark" ? "controls.switchToLight" : "controls.switchToDark",
  );

  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const checkForUpdates = useCallback(
    async (manual: boolean, proxyOverride?: string | null) => {
      if (!("__TAURI_INTERNALS__" in window)) {
        if (!manual) return;
        setUpdateStatus("error");
        setUpdateError(t("updater.unavailable"));
        setBannerDismissed(false);
        return;
      }
      setUpdateStatus("checking");
      setUpdateError(null);
      if (manual) setBannerDismissed(false);
      try {
        const resolvedProxy = await invoke<string | null>(
          "resolve_update_proxy",
          proxyOverride ? { proxyOverride } : undefined,
        ).catch(() => null);
        const update = await check(
          resolvedProxy ? { proxy: resolvedProxy } : undefined,
        );
        if (update) {
          setAvailableUpdate(update);
          setUpdateStatus("available");
          setBannerDismissed(false);
        } else {
          setAvailableUpdate(null);
          setUpdateStatus(manual ? "up-to-date" : "idle");
        }
      } catch (e) {
        if (manual) {
          setUpdateStatus("error");
          setUpdateError(e instanceof Error ? e.message : String(e));
          setBannerDismissed(false);
        } else {
          // Silent startup check: never surface offline/dev-mode failures.
          setUpdateStatus("idle");
        }
      }
    },
    [t],
  );

  // Keep the tray listener on the latest logic without re-subscribing.
  const checkForUpdatesRef = useRef(checkForUpdates);
  checkForUpdatesRef.current = checkForUpdates;

  const installUpdate = useCallback(async () => {
    if (!availableUpdate) return;
    setUpdateStatus("downloading");
    setDownloadProgress(0);
    setUpdateError(null);
    let downloadedBytes = 0;
    let totalBytes = 0;
    try {
      await availableUpdate.downloadAndInstall((event) => {
        switch (event.event) {
          case "Started":
            totalBytes = event.data.contentLength ?? 0;
            downloadedBytes = 0;
            setDownloadProgress(totalBytes > 0 ? 0 : null);
            break;
          case "Progress":
            downloadedBytes += event.data.chunkLength;
            if (totalBytes > 0) {
              setDownloadProgress(
                Math.min(100, Math.round((downloadedBytes / totalBytes) * 100)),
              );
            }
            break;
          case "Finished":
            setDownloadProgress(100);
            break;
        }
      });
      await relaunch();
    } catch (e) {
      setUpdateStatus("error");
      setUpdateError(e instanceof Error ? e.message : String(e));
      setDownloadProgress(null);
    }
  }, [availableUpdate]);

  // Load persisted settings first so the analytics fetch uses customPath.
  useEffect(() => {
    let cancelled = false;
    invoke<AppSettings>("get_settings")
      .then((s) => {
        if (cancelled) return;
        setSettings(s);
        syncAppLanguage(s.language);
      })
      .catch(() => {
        // Settings unavailable (e.g. preview outside Tauri); keep defaults.
        syncAppLanguage(null);
      })
      .finally(() => {
        if (!cancelled) setSettingsLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  // Keep <html lang> in sync with the active UI language (accessibility).
  useEffect(() => {
    document.documentElement.lang = normalizeLanguage(
      i18n.resolvedLanguage ?? i18n.language,
    );
  });

  // App version for highlighting the current release in the changelog.
  useEffect(() => {
    let cancelled = false;
    if (!("__TAURI_INTERNALS__" in window)) return;
    getVersion()
      .then((v) => {
        if (!cancelled) setAppVersion(v);
      })
      .catch(() => {
        // Keep null on failure (e.g. preview outside Tauri).
      });
    return () => {
      cancelled = true;
    };
  }, []);

  // Re-fetch whenever the filter, data path, or a manual/tray refresh changes.
  useEffect(() => {
    if (!settingsLoaded) return;
    let cancelled = false;
    setLoading(true);
    const { startDate, endDate } = computeDateRange(
      dateRange,
      customStart,
      customEnd,
    );
    const filter: AnalyticsFilter = {
      startDate,
      endDate,
      agentId: selectedAgent,
      modelKey: selectedModel || null,
    };
    invoke<AnalyticsReport>("get_analytics", {
      filter,
      refreshKey,
    })
      .then((r) => {
        if (!cancelled) {
          setReport(r);
          setError(null);
        }
      })
      .catch((e: unknown) => {
        if (!cancelled) {
          setError(e instanceof Error ? e.message : String(e));
        }
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [
    settingsLoaded,
    dateRange,
    customStart,
    customEnd,
    selectedModel,
    selectedAgent,
    refreshKey,
  ]);

  useEffect(() => {
    const midnight = new Date();
    midnight.setHours(24, 0, 0, 0);
    const timer = window.setTimeout(
      () => setRefreshKey((k) => k + 1),
      midnight.getTime() - Date.now(),
    );
    return () => window.clearTimeout(timer);
  }, [refreshKey]);

  // Silent update check once at startup (guarded outside Tauri).
  useEffect(() => {
    if ("__TAURI_INTERNALS__" in window) {
      void checkForUpdatesRef.current(false);
    }
  }, []);

  // Tray events; guarded so previewing outside Tauri never crashes.
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let cancelled = false;
    const unlistens: UnlistenFn[] = [];
    Promise.all([
      listen("tray-refresh", () => setRefreshKey((k) => k + 1)),
      listen("tray-open-settings", () => setSettingsOpen(true)),
      listen("tray-check-updates", () => {
        setSettingsOpen(true);
        void checkForUpdatesRef.current(true);
      }),
      listen<string>("tray-language-changed", (event) => {
        const next = normalizeLanguage(event.payload);
        void i18n.changeLanguage(next);
        setSettings((prev) =>
          prev
            ? { ...prev, language: next }
            : { customPath: null, language: next, proxyUrl: null, theme: null },
        );
      }),
    ])
      .then((fns) => {
        if (cancelled) {
          fns.forEach((fn) => fn());
        } else {
          unlistens.push(...fns);
        }
      })
      .catch(() => {
        // Not running under Tauri; tray events are unavailable.
      });
    return () => {
      cancelled = true;
      unlistens.forEach((fn) => fn());
    };
  }, []);

  function refresh() {
    setRefreshKey((k) => k + 1);
  }

  async function handleLanguageChange(next: string) {
    const normalized = normalizeLanguage(next);
    setSavingPreference(true);
    try {
      await i18n.changeLanguage(normalized);
      const saved = await invoke<AppSettings>("save_settings", {
        settings: {
          agentPaths: settings?.agentPaths,
          customPath: settings?.customPath ?? null,
          language: normalized,
          proxyUrl: settings?.proxyUrl ?? null,
          theme: settings?.theme ?? "dark",
        },
      });
      setSettings(saved);
      if ("__TAURI_INTERNALS__" in window) {
        invoke("set_tray_language", { language: normalized }).catch(() => {});
      }
    } catch {
      // changeLanguage/persistence are best-effort (e.g. preview outside Tauri).
    } finally {
      setSavingPreference(false);
    }
  }

  async function toggleTheme() {
    const next: AppSettings = {
      customPath: null,
      language: null,
      proxyUrl: null,
      ...settings,
      theme: theme === "dark" ? "light" : "dark",
    };
    setSavingPreference(true);
    setThemeError(null);
    try {
      const saved =
        "__TAURI_INTERNALS__" in window
          ? await invoke<AppSettings>("save_settings", { settings: next })
          : next;
      setSettings(saved);
    } catch (e) {
      setThemeError(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingPreference(false);
    }
  }

  async function handleSaveSettings(
    customPath: string | null,
    proxyUrl: string | null,
    agentPaths: AgentPaths,
  ): Promise<void> {
    const saved = await invoke<AppSettings>("save_settings", {
      settings: {
        customPath: null,
        agentPaths: { ...agentPaths, opencode: customPath ?? undefined },
        language: settings?.language ?? null,
        proxyUrl,
        theme,
      },
    });
    setSettings(saved);
    setSettingsOpen(false);
    refresh();
  }

  const source = report?.source ?? null;
  const warnings = report?.warnings ?? [];
  const noDataSource =
    report !== null && report.sources.every((s) => s.status === "missing");
  const hasRecords = (report?.daily.length ?? 0) > 0;
  const canExport =
    !loading &&
    !error &&
    !noDataSource &&
    (hasRecords || (report?.rawUsage.length ?? 0) > 0);

  return (
    <div className="min-h-screen bg-slate-950 text-slate-100">
      <header className="border-b border-slate-800 px-6 py-4">
        <div className="flex flex-wrap items-center gap-3">
          <Icon name="token" size={28} className="text-amber-400" filled />
          <h1 className="text-xl font-semibold tracking-tight">TokenTray</h1>
        </div>

        <div className="mt-4 flex flex-wrap items-center gap-3">
          <div className="flex items-center gap-2">
            <Icon name="calendar_today" size={18} className="text-slate-500" />
            <div className="flex divide-x divide-slate-800 overflow-hidden rounded-lg border border-slate-800">
              {RANGE_PRESETS.map((preset) => (
                <button
                  key={preset.id}
                  type="button"
                  onClick={() => setDateRange(preset.id)}
                  className={
                    dateRange === preset.id
                      ? "bg-amber-400/15 px-3 py-1.5 text-xs font-medium text-amber-300"
                      : "px-3 py-1.5 text-xs font-medium text-slate-400 hover:bg-slate-800 hover:text-slate-200"
                  }
                >
                  {t(preset.labelKey)}
                </button>
              ))}
            </div>
          </div>

          {dateRange === "custom" && (
            <div className="flex items-center gap-2">
              <input
                type="date"
                value={customStart}
                onChange={(e) => setCustomStart(e.target.value)}
                aria-label={t("range.startDate")}
                className={DATE_INPUT_CLASS}
              />
              <span className="text-slate-500">–</span>
              <input
                type="date"
                value={customEnd}
                onChange={(e) => setCustomEnd(e.target.value)}
                aria-label={t("range.endDate")}
                className={DATE_INPUT_CLASS}
              />
            </div>
          )}

          <label className="flex items-center gap-2">
            <Icon name="apps" size={18} className="text-slate-500" />
            <select
              value={selectedAgent ?? ""}
              className={SELECT_CLASS}
              aria-label={t("agents.agent")}
              onChange={(e) => {
                const agent = report?.sources.find(
                  (s) => s.agentId === e.target.value,
                );
                setSelectedAgent(agent?.agentId ?? null);
                setSelectedModel("");
              }}
            >
              <option value="">{t("agents.all")}</option>
              {report?.sources.map((s) => (
                <option key={s.agentId} value={s.agentId}>
                  {agentNames[s.agentId]}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-2">
            <Icon name="filter_list" size={18} className="text-slate-500" />
            <select
              value={selectedModel}
              onChange={(e) => setSelectedModel(e.target.value)}
              aria-label={t("controls.modelFilter")}
              className={`${SELECT_CLASS} max-w-56`}
            >
              <option value="">{t("controls.allModels")}</option>
              {(report?.availableModels ?? []).map((model) => (
                <option key={model} value={model}>
                  {model.replace(/^unknown-agy\//, agentNames.agy + "/")}
                </option>
              ))}
            </select>
          </label>

          <div className="ml-auto flex flex-wrap items-center gap-2">
            <label className="flex items-center gap-2">
              <Icon name="translate" size={18} className="text-slate-500" />
              <select
                value={normalizeLanguage(
                  i18n.resolvedLanguage ?? i18n.language,
                )}
                onChange={(e) => void handleLanguageChange(e.target.value)}
                disabled={savingPreference}
                aria-label={t("controls.language")}
                className={SELECT_CLASS}
              >
                {SUPPORTED_LANGUAGES.map((lang) => (
                  <option key={lang} value={lang}>
                    {LANGUAGE_LABELS[lang]}
                  </option>
                ))}
              </select>
            </label>
            <ExcelExport report={canExport ? report : null} />
            <button
              type="button"
              onClick={refresh}
              disabled={loading}
              aria-label={t("controls.refresh")}
              className={ICON_BUTTON_CLASS}
            >
              <Icon
                name="refresh"
                size={18}
                className={loading ? "animate-spin" : undefined}
              />
            </button>
            <button
              type="button"
              onClick={() => setChangelogOpen(true)}
              title={t("controls.changelog")}
              aria-label={t("controls.changelog")}
              className={ICON_BUTTON_CLASS}
            >
              <Icon name="history" size={18} />
            </button>
            <button
              type="button"
              onClick={() => void toggleTheme()}
              disabled={
                !settingsLoaded ||
                savingPreference ||
                (!settings && "__TAURI_INTERNALS__" in window)
              }
              title={themeAction}
              aria-label={themeAction}
              className={ICON_BUTTON_CLASS}
            >
              <Icon
                name={theme === "dark" ? "light_mode" : "dark_mode"}
                size={18}
              />
            </button>
            <button
              type="button"
              onClick={() => setSettingsOpen(true)}
              disabled={savingPreference}
              aria-label={t("controls.openSettings")}
              className={ICON_BUTTON_CLASS}
            >
              <Icon name="settings" size={18} />
            </button>
          </div>
        </div>
        {themeError && (
          <p role="alert" className="mt-2 text-right text-xs text-rose-300">
            {themeError}
          </p>
        )}
      </header>

      <main className="mx-auto max-w-7xl space-y-4 p-6">
        {!bannerDismissed &&
          !settingsOpen &&
          (updateStatus === "available" || updateStatus === "downloading") && (
            <UpdateBanner
              status={updateStatus}
              version={availableUpdate?.version ?? null}
              onOpenSettings={() => setSettingsOpen(true)}
              onDismiss={() => setBannerDismissed(true)}
            />
          )}

        {error && (
          <div className="flex items-center gap-3 rounded-xl border border-rose-900 bg-rose-950/60 px-4 py-3 text-sm text-rose-300">
            <Icon name="warning" size={18} className="shrink-0" />
            <span className="flex-1">{t("state.loadFailed", { error })}</span>
            <button
              type="button"
              onClick={refresh}
              className="shrink-0 rounded-lg border border-rose-800 px-3 py-1.5 hover:bg-rose-900/40"
            >
              {t("state.retry")}
            </button>
          </div>
        )}

        {warnings.length > 0 && (
          <div className="rounded-xl border border-amber-900/60 bg-amber-950/40">
            <button
              type="button"
              onClick={() => setWarningsOpen((open) => !open)}
              className="flex w-full items-center gap-2 px-4 py-2.5 text-left text-sm text-amber-300"
            >
              <Icon name="warning" size={16} className="shrink-0" />
              <span>
                {t("state.warningsCount", { count: warnings.length })}
              </span>
              <Icon
                name={warningsOpen ? "expand_less" : "expand_more"}
                size={16}
                className="ml-auto shrink-0"
              />
            </button>
            {warningsOpen && (
              <ul className="list-disc space-y-1 px-4 pb-3 pl-10 text-xs text-amber-200/80">
                {warnings.map((warning, i) => (
                  <li key={i}>{warning}</li>
                ))}
              </ul>
            )}
          </div>
        )}

        {report && !loading && !error && <AgentBreakdown report={report} />}
        {loading ? (
          <LoadingSkeleton />
        ) : noDataSource ? (
          <NoDataSourceState onOpenSettings={() => setSettingsOpen(true)} />
        ) : report && !hasRecords && !report.today.summary.observations ? (
          report.rawUsage.length ? null : (
            <NoRecordsState />
          )
        ) : report && !error ? (
          <>
            <section>
              <h2 className="mb-3 text-sm font-semibold">
                {t("kpi.selectedPeriod")}
                <span className="ml-2 text-xs font-normal text-slate-400">
                  {report.filter.startDate || report.filter.endDate
                    ? `${report.filter.startDate ?? "…"} – ${report.filter.endDate ?? "…"}`
                    : t("range.all")}
                </span>
              </h2>
              <KpiCards summary={report.summary} />
            </section>
            <section>
              <h2 className="mb-3 text-sm font-semibold">
                {t("kpi.today")}
                <span className="ml-2 text-xs font-normal text-slate-400">
                  {report.today.date} ·{" "}
                  {report.filter.agentId
                    ? agentNames[report.filter.agentId]
                    : t("agents.all")}
                </span>
              </h2>
              <KpiCards
                summary={report.today.summary}
                agents={
                  report.filter.agentId || !report.today.summary.observations
                    ? undefined
                    : report.today.agents
                }
              />
            </section>
            {hasRecords && (
              <>
                <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                  <TokenUsageChart daily={report.daily} />
                  <CacheHitRateChart daily={report.daily} />
                </div>
                <PerformanceChart daily={report.daily} />
                <ModelBreakdown models={report.models} />
              </>
            )}
          </>
        ) : null}
      </main>

      {settingsOpen && (
        <SettingsModal
          source={source}
          customPath={
            settings?.agentPaths?.opencode ?? settings?.customPath ?? null
          }
          agentPaths={settings?.agentPaths ?? {}}
          proxyUrl={settings?.proxyUrl ?? null}
          onClose={() => setSettingsOpen(false)}
          onSave={handleSaveSettings}
          updateStatus={updateStatus}
          availableVersion={availableUpdate?.version ?? null}
          updateError={updateError}
          onCheckUpdates={(proxyOverride) =>
            void checkForUpdates(true, proxyOverride)
          }
          onOpenChangelog={() => {
            setSettingsOpen(false);
            setChangelogOpen(true);
          }}
          updateNotes={availableUpdate?.body ?? null}
          downloadProgress={downloadProgress}
          onInstallUpdate={() => void installUpdate()}
        />
      )}

      <ChangelogModal
        open={changelogOpen}
        onClose={() => setChangelogOpen(false)}
        currentVersion={appVersion}
      />
    </div>
  );
}
