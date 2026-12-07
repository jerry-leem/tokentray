import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { UnlistenFn } from "@tauri-apps/api/event";
import CacheHitRateChart from "./components/CacheHitRateChart";
import Icon from "./components/Icon";
import KpiCards from "./components/KpiCards";
import ModelBreakdown from "./components/ModelBreakdown";
import PerformanceChart from "./components/PerformanceChart";
import SettingsModal from "./components/SettingsModal";
import TokenUsageChart from "./components/TokenUsageChart";
import type {
  AnalyticsFilter,
  AnalyticsReport,
  AppSettings,
  DateRangePreset,
  DataSourceInfo,
} from "./types/analytics";
import { computeDateRange, formatLocalDate } from "./utils/format";

const RANGE_PRESETS: Array<{ id: DateRangePreset; label: string }> = [
  { id: "7d", label: "7D" },
  { id: "30d", label: "30D" },
  { id: "90d", label: "90D" },
  { id: "all", label: "All" },
  { id: "custom", label: "Custom" },
];

const LANGUAGES = ["en", "ko", "ja", "zh-CN", "vi"];

const SELECT_CLASS =
  "rounded-lg border border-slate-800 bg-slate-900 px-2 py-1.5 text-xs text-slate-200 focus:border-amber-400 focus:outline-none";
const DATE_INPUT_CLASS =
  "rounded-lg border border-slate-800 bg-slate-900 px-2 py-1 text-xs text-slate-200 [color-scheme:dark] focus:border-amber-400 focus:outline-none";
const ICON_BUTTON_CLASS =
  "rounded-lg border border-slate-800 bg-slate-900 p-2 text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50";

function SourceBadge({ source }: { source: DataSourceInfo | null }) {
  if (!source) {
    return (
      <span className="flex items-center gap-1.5 rounded-full border border-slate-800 bg-slate-900 px-3 py-1 text-xs text-slate-500">
        <Icon name="database_off" size={14} />
        Loading source…
      </span>
    );
  }
  if (source.kind === "sqlite") {
    return (
      <span className="flex min-w-0 items-center gap-1.5 rounded-full border border-emerald-800 bg-emerald-950/60 px-3 py-1 text-xs text-emerald-300">
        <Icon name="database" size={14} className="shrink-0" />
        <span className="shrink-0 font-medium">SQLite</span>
        {source.path && (
          <span className="max-w-64 truncate text-emerald-500/80" title={source.path}>
            {source.path}
          </span>
        )}
      </span>
    );
  }
  if (source.kind === "legacyJson") {
    return (
      <span className="flex min-w-0 items-center gap-1.5 rounded-full border border-amber-800 bg-amber-950/60 px-3 py-1 text-xs text-amber-300">
        <Icon name="folder_open" size={14} className="shrink-0" />
        <span className="shrink-0 font-medium">Legacy JSON</span>
        {source.path && (
          <span className="max-w-64 truncate text-amber-500/80" title={source.path}>
            {source.path}
          </span>
        )}
      </span>
    );
  }
  return (
    <span className="flex items-center gap-1.5 rounded-full border border-rose-900 bg-rose-950/60 px-3 py-1 text-xs text-rose-300">
      <Icon name="database_off" size={14} />
      <span className="font-medium">No Data Source</span>
    </span>
  );
}

function LoadingSkeleton() {
  return (
    <div className="space-y-4" aria-busy="true" aria-label="Loading analytics">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-6">
        {Array.from({ length: 6 }, (_, i) => (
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
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-slate-800 bg-slate-900 px-6 py-16 text-center">
      <Icon name="database_off" size={40} className="text-slate-600" />
      <p className="text-base font-medium text-slate-200">
        No OpenCode data source found
      </p>
      <p className="max-w-md text-sm text-slate-500">
        TokenTray could not find an OpenCode SQLite database or legacy JSON
        storage. Set a custom path in Settings, or make sure OpenCode has
        recorded some usage.
      </p>
      <button
        type="button"
        onClick={onOpenSettings}
        className="mt-2 flex items-center gap-1.5 rounded-lg bg-amber-400 px-4 py-2 text-sm font-medium text-slate-950 hover:bg-amber-300"
      >
        <Icon name="settings" size={16} />
        Open Settings
      </button>
    </div>
  );
}

function NoRecordsState() {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-slate-800 bg-slate-900 px-6 py-16 text-center">
      <Icon name="search_off" size={40} className="text-slate-600" />
      <p className="text-base font-medium text-slate-200">
        No records for this filter
      </p>
      <p className="max-w-md text-sm text-slate-500">
        Try a wider date range or clear the model filter.
      </p>
    </div>
  );
}

export default function App() {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [report, setReport] = useState<AnalyticsReport | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [dateRange, setDateRange] = useState<DateRangePreset>("30d");
  const [customStart, setCustomStart] = useState(() =>
    formatLocalDate(new Date()),
  );
  const [customEnd, setCustomEnd] = useState(() => formatLocalDate(new Date()));
  const [selectedModel, setSelectedModel] = useState("");
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  const [warningsOpen, setWarningsOpen] = useState(true);

  // Load persisted settings first so the analytics fetch uses customPath.
  useEffect(() => {
    let cancelled = false;
    invoke<AppSettings>("get_settings")
      .then((s) => {
        if (!cancelled) setSettings(s);
      })
      .catch(() => {
        // Settings unavailable (e.g. preview outside Tauri); keep defaults.
      })
      .finally(() => {
        if (!cancelled) setSettingsLoaded(true);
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
      modelKey: selectedModel || null,
    };
    invoke<AnalyticsReport>("get_analytics", {
      filter,
      customPath: settings?.customPath ?? null,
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
    settings?.customPath,
    refreshKey,
  ]);

  // Tray events; guarded so previewing outside Tauri never crashes.
  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    let cancelled = false;
    const unlistens: UnlistenFn[] = [];
    Promise.all([
      listen("tray-refresh", () => setRefreshKey((k) => k + 1)),
      listen("tray-open-settings", () => setSettingsOpen(true)),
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
    const updated: AppSettings = {
      customPath: settings?.customPath ?? null,
      language: next,
    };
    try {
      const saved = await invoke<AppSettings>("save_settings", {
        settings: updated,
      });
      setSettings(saved);
    } catch {
      // Language persistence is best-effort until Phase 4 i18n lands.
    }
  }

  async function handleSaveSettings(customPath: string | null): Promise<void> {
    const saved = await invoke<AppSettings>("save_settings", {
      settings: { customPath, language: settings?.language ?? null },
    });
    setSettings(saved);
    setSettingsOpen(false);
    refresh();
  }

  const source = report?.source ?? null;
  const warnings = report?.warnings ?? [];
  const noDataSource = report !== null && report.source.kind === "none";
  const hasRecords = (report?.daily.length ?? 0) > 0;

  return (
    <div className="min-h-screen bg-slate-950 text-slate-100">
      <header className="border-b border-slate-800 px-6 py-4">
        <div className="flex flex-wrap items-center gap-3">
          <Icon name="token" size={28} className="text-amber-400" filled />
          <h1 className="text-xl font-semibold tracking-tight">TokenTray</h1>
          <div className="ml-auto min-w-0">
            <SourceBadge source={source} />
          </div>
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
                  {preset.label}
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
                aria-label="Start date"
                className={DATE_INPUT_CLASS}
              />
              <span className="text-slate-500">–</span>
              <input
                type="date"
                value={customEnd}
                onChange={(e) => setCustomEnd(e.target.value)}
                aria-label="End date"
                className={DATE_INPUT_CLASS}
              />
            </div>
          )}

          <label className="flex items-center gap-2">
            <Icon name="filter_list" size={18} className="text-slate-500" />
            <select
              value={selectedModel}
              onChange={(e) => setSelectedModel(e.target.value)}
              aria-label="Model filter"
              className={`${SELECT_CLASS} max-w-56`}
            >
              <option value="">All Models</option>
              {(report?.availableModels ?? []).map((model) => (
                <option key={model} value={model}>
                  {model}
                </option>
              ))}
            </select>
          </label>

          <div className="ml-auto flex items-center gap-2">
            <label className="flex items-center gap-2">
              <Icon name="translate" size={18} className="text-slate-500" />
              <select
                value={settings?.language ?? "en"}
                onChange={(e) => void handleLanguageChange(e.target.value)}
                aria-label="Language"
                className={SELECT_CLASS}
              >
                {LANGUAGES.map((lang) => (
                  <option key={lang} value={lang}>
                    {lang}
                  </option>
                ))}
              </select>
            </label>
            <button
              type="button"
              onClick={refresh}
              disabled={loading}
              aria-label="Refresh analytics"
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
              onClick={() => setSettingsOpen(true)}
              aria-label="Open settings"
              className={ICON_BUTTON_CLASS}
            >
              <Icon name="settings" size={18} />
            </button>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-7xl space-y-4 p-6">
        {error && (
          <div className="flex items-center gap-3 rounded-xl border border-rose-900 bg-rose-950/60 px-4 py-3 text-sm text-rose-300">
            <Icon name="warning" size={18} className="shrink-0" />
            <span className="flex-1">
              Failed to load analytics: {error}
            </span>
            <button
              type="button"
              onClick={refresh}
              className="shrink-0 rounded-lg border border-rose-800 px-3 py-1.5 hover:bg-rose-900/40"
            >
              Retry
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
                {warnings.length} {warnings.length === 1 ? "warning" : "warnings"}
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

        {loading && !report ? (
          <LoadingSkeleton />
        ) : noDataSource ? (
          <NoDataSourceState onOpenSettings={() => setSettingsOpen(true)} />
        ) : report && !hasRecords ? (
          <NoRecordsState />
        ) : report ? (
          <>
            <KpiCards summary={report.summary} />
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <TokenUsageChart daily={report.daily} />
              <CacheHitRateChart daily={report.daily} />
            </div>
            <PerformanceChart daily={report.daily} />
            <ModelBreakdown models={report.models} />
          </>
        ) : null}
      </main>

      {settingsOpen && (
        <SettingsModal
          source={source}
          customPath={settings?.customPath ?? null}
          onClose={() => setSettingsOpen(false)}
          onSave={handleSaveSettings}
        />
      )}
    </div>
  );
}
