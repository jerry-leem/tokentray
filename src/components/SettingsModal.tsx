import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Trans, useTranslation } from "react-i18next";
import {
  agentNames,
  type AgentPaths,
  type DataSourceInfo,
  type Theme,
} from "../types/analytics";
import Icon from "./Icon";
import type { UpdateStatus } from "./UpdateBanner";

interface SettingsModalProps {
  source: DataSourceInfo | null;
  customPath: string | null;
  agentPaths: AgentPaths;
  proxyUrl: string | null;
  theme: Theme;
  onClose: () => void;
  onSave: (
    customPath: string | null,
    proxyUrl: string | null,
    theme: Theme,
    paths: AgentPaths,
  ) => Promise<void>;
  updateStatus: UpdateStatus;
  availableVersion: string | null;
  updateError: string | null;
  onCheckUpdates: (proxyOverride?: string | null) => void;
  /** Closes settings and opens the changelog modal. */
  onOpenChangelog: () => void;
}

const KIND_LABEL_KEYS: Record<DataSourceInfo["kind"], string> = {
  sqlite: "app.sourceSqlite",
  legacyJson: "app.sourceLegacyJson",
  none: "app.noDataSource",
};

export default function SettingsModal({
  source,
  customPath,
  agentPaths,
  proxyUrl,
  theme,
  onClose,
  onSave,
  updateStatus,
  availableVersion,
  updateError,
  onCheckUpdates,
  onOpenChangelog,
}: SettingsModalProps) {
  const { t } = useTranslation();
  const [paths, setPaths] = useState(agentPaths);
  const [value, setValue] = useState(customPath ?? "");
  const [proxyValue, setProxyValue] = useState(proxyUrl ?? "");
  const [selectedTheme, setSelectedTheme] = useState(theme);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [appVersion, setAppVersion] = useState("0.1.0");

  useEffect(() => {
    let cancelled = false;
    if (!("__TAURI_INTERNALS__" in window)) return;
    getVersion()
      .then((v) => {
        if (!cancelled) setAppVersion(v);
      })
      .catch(() => {
        // Keep the fallback version outside Tauri or on failure.
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape" && !saving) onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, saving]);

  async function handleSave(
    path: string | null,
    proxy: string | null,
    nextTheme: Theme,
    nextPaths = paths,
  ) {
    setSaving(true);
    setError(null);
    try {
      await onSave(path, proxy, nextTheme, nextPaths);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget && !saving) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("settings.title")}
        className="max-h-full w-full max-w-lg overflow-y-auto rounded-xl border border-slate-800 bg-slate-900 p-6 shadow-2xl"
      >
        <div className="mb-4 flex items-center gap-2">
          <Icon name="settings" size={20} className="text-amber-400" />
          <h2 className="text-base font-semibold text-slate-100">
            {t("settings.title")}
          </h2>
          <button
            type="button"
            onClick={onClose}
            disabled={saving}
            className="ml-auto rounded-lg p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50"
            aria-label={t("settings.close")}
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        <label className="mb-4 flex items-center justify-between gap-3 text-sm font-medium text-slate-300">
          {t("settings.theme")}
          <select
            value={selectedTheme}
            onChange={(e) =>
              setSelectedTheme(e.target.value === "light" ? "light" : "dark")
            }
            disabled={saving}
            className="rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-sm text-slate-100 focus:border-amber-400 focus:outline-none"
          >
            <option value="light">{t("settings.themeLight")}</option>
            <option value="dark">{t("settings.themeDark")}</option>
          </select>
        </label>

        <section className="mb-5 rounded-lg border border-slate-800 bg-slate-950 p-3 text-sm">
          <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
            OpenCode · {t("settings.currentSource")}
          </p>
          <dl className="space-y-1">
            <div className="flex gap-2">
              <dt className="w-28 shrink-0 text-slate-500">
                {t("settings.kind")}
              </dt>
              <dd className="text-slate-200">
                {source ? t(KIND_LABEL_KEYS[source.kind]) : "—"}
              </dd>
            </div>
            <div className="flex gap-2">
              <dt className="w-28 shrink-0 text-slate-500">
                {t("settings.path")}
              </dt>
              <dd
                className="truncate text-slate-200"
                title={source?.path ?? undefined}
              >
                {source?.path ?? t("settings.notFound")}
              </dd>
            </div>
            <div className="flex gap-2">
              <dt className="w-28 shrink-0 text-slate-500">
                {t("settings.resolvedFrom")}
              </dt>
              <dd className="text-slate-200">{source?.resolvedFrom ?? "—"}</dd>
            </div>
          </dl>
        </section>

        <label
          htmlFor="custom-path"
          className="mb-1 block text-sm font-medium text-slate-300"
        >
          {t("settings.customPath")}
        </label>
        <input
          id="custom-path"
          type="text"
          value={value}
          onChange={(e) => setValue(e.target.value)}
          disabled={saving}
          placeholder={t("settings.placeholder")}
          className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-600 focus:border-amber-400 focus:outline-none disabled:opacity-50"
        />
        <p className="mt-1.5 text-xs leading-relaxed text-slate-500">
          <Trans
            i18nKey="settings.hint"
            components={{ 0: <code />, 1: <code /> }}
          />
        </p>

        {(["codex", "claude", "agy"] as const).map((id) => (
          <label key={id} className="mt-3 block text-sm text-slate-300">
            {agentNames[id]} · {t("settings.path")}
            <input
              className="mt-1 w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm"
              disabled={saving}
              value={paths[id] ?? ""}
              placeholder={
                {
                  codex: "~/.codex",
                  claude: "~/.claude",
                  agy: "~/.gemini/antigravity-cli/brain",
                }[id]
              }
              onChange={(e) => setPaths({ ...paths, [id]: e.target.value })}
            />
          </label>
        ))}
        <section className="mt-5 rounded-lg border border-slate-800 bg-slate-950 p-3 text-sm">
          <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
            {t("settings.updates")}
          </p>
          <div className="flex items-center gap-2">
            <span className="text-slate-500">
              {t("settings.currentVersion")}
            </span>
            <span className="text-slate-200">v{appVersion}</span>
            <button
              type="button"
              onClick={onOpenChangelog}
              className="flex items-center gap-1.5 rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-800"
            >
              <Icon name="history" size={14} />
              {t("settings.viewChangelog")}
            </button>
            <button
              type="button"
              onClick={() => onCheckUpdates(proxyValue.trim() || null)}
              disabled={
                updateStatus === "checking" || updateStatus === "downloading"
              }
              className="ml-auto flex items-center gap-1.5 rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-800 disabled:opacity-50"
            >
              <Icon
                name={
                  updateStatus === "checking" ? "progress_activity" : "upgrade"
                }
                size={16}
                className={
                  updateStatus === "checking" ? "animate-spin" : undefined
                }
              />
              {t("settings.checkUpdates")}
            </button>
          </div>
          <div className="mt-3 border-t border-slate-800 pt-3">
            <label
              htmlFor="update-proxy"
              className="mb-1 block text-xs font-medium text-slate-300"
            >
              {t("settings.proxyUrl")}
            </label>
            <input
              id="update-proxy"
              type="text"
              value={proxyValue}
              onChange={(e) => setProxyValue(e.target.value)}
              disabled={saving}
              placeholder={t("settings.proxyPlaceholder")}
              className="w-full rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-xs text-slate-100 placeholder:text-slate-600 focus:border-amber-400 focus:outline-none disabled:opacity-50"
            />
            <p className="mt-1 text-xs leading-relaxed text-slate-500">
              {t("settings.proxyHint")}
            </p>
          </div>
          {updateStatus === "checking" && (
            <p className="mt-2 text-xs text-slate-400">
              {t("updater.checking")}
            </p>
          )}
          {updateStatus === "up-to-date" && (
            <p className="mt-2 text-xs text-emerald-400">
              {t("updater.upToDate")}
            </p>
          )}
          {updateStatus === "available" && (
            <p className="mt-2 text-xs text-amber-400">
              {t("updater.availableShort", { version: availableVersion ?? "" })}
            </p>
          )}
          {updateStatus === "downloading" && (
            <p className="mt-2 text-xs text-amber-400">
              {t("updater.downloading")}
            </p>
          )}
          {updateStatus === "error" && (
            <p className="mt-2 text-xs text-rose-400">
              {t("updater.errorMessage", { error: updateError ?? "" })}
            </p>
          )}
        </section>

        {error && (
          <p className="mt-3 flex items-start gap-1.5 text-sm text-rose-400">
            <Icon name="warning" size={16} className="mt-0.5 shrink-0" />
            <span>{error}</span>
          </p>
        )}

        <div className="mt-6 flex items-center gap-2">
          <button
            type="button"
            onClick={() => {
              setValue("");
              setProxyValue("");
              setSelectedTheme("dark");
              setPaths({});
              void handleSave(null, null, "dark", {});
            }}
            disabled={saving}
            className="flex items-center gap-1.5 rounded-lg border border-slate-700 px-3 py-2 text-sm text-slate-300 hover:bg-slate-800 disabled:opacity-50"
          >
            <Icon name="restart_alt" size={16} />
            {t("settings.reset")}
          </button>
          <div className="ml-auto flex gap-2">
            <button
              type="button"
              onClick={onClose}
              disabled={saving}
              className="rounded-lg px-3 py-2 text-sm text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50"
            >
              {t("settings.cancel")}
            </button>
            <button
              type="button"
              onClick={() =>
                void handleSave(
                  value.trim() || null,
                  proxyValue.trim() || null,
                  selectedTheme,
                )
              }
              disabled={saving}
              className="flex items-center gap-1.5 rounded-lg bg-amber-400 px-4 py-2 text-sm font-medium text-slate-950 hover:bg-amber-300 disabled:opacity-50"
            >
              <Icon name={saving ? "progress_activity" : "save"} size={16} />
              {saving ? t("settings.saving") : t("settings.save")}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
