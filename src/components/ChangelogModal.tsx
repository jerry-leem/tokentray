import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import type {
  ChangeType,
  ChangelogEntry,
  ChangelogRelease,
  ChangelogResponse,
} from "../types/changelog";
import Icon from "./Icon";

interface ChangelogModalProps {
  open: boolean;
  onClose: () => void;
  currentVersion?: string | null;
}

const TYPE_BADGE_CLASS: Record<string, string> = {
  added: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30",
  changed: "bg-sky-500/15 text-sky-300 border-sky-500/30",
  fixed: "bg-amber-500/15 text-amber-300 border-amber-500/30",
  removed: "bg-rose-500/15 text-rose-300 border-rose-500/30",
};

function typeBadgeClass(type: ChangeType): string {
  return TYPE_BADGE_CLASS[type] ?? "bg-slate-500/15 text-slate-300 border-slate-500/30";
}

function ChangeRow({ entry }: { entry: ChangelogEntry }) {
  const { t, i18n } = useTranslation();
  const text = i18n.language?.startsWith("ko") ? entry.ko : entry.en;
  const typeLabel = t(`changelog.types.${entry.type}`, {
    defaultValue: entry.type,
  });
  return (
    <li className="flex items-start gap-2">
      <span
        className={`mt-0.5 shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide ${typeBadgeClass(entry.type)}`}
      >
        {typeLabel}
      </span>
      <span className="text-sm leading-relaxed text-slate-300">
        {text || entry.en || entry.ko}
      </span>
    </li>
  );
}

function ReleaseCard({
  release,
  isCurrent,
}: {
  release: ChangelogRelease;
  isCurrent: boolean;
}) {
  const { t, i18n } = useTranslation();
  const summary = release.summary;
  const summaryText =
    (i18n.language?.startsWith("ko") ? summary?.ko : summary?.en) ||
    summary?.en ||
    summary?.ko ||
    "";
  return (
    <article className="rounded-xl border border-slate-800 bg-slate-950 p-4">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="text-sm font-semibold text-slate-100">
          v{release.version}
        </h3>
        {isCurrent && (
          <span className="rounded-full border border-emerald-500/30 bg-emerald-500/15 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
            {t("changelog.currentBadge")}
          </span>
        )}
        <span className="ml-auto text-xs text-slate-500">{release.date}</span>
      </div>
      {summaryText && (
        <p className="mt-1.5 text-xs leading-relaxed text-slate-400">
          {summaryText}
        </p>
      )}
      {release.changes.length > 0 && (
        <ul className="mt-3 space-y-1.5">
          {release.changes.map((entry, i) => (
            <ChangeRow key={i} entry={entry} />
          ))}
        </ul>
      )}
    </article>
  );
}

export default function ChangelogModal({
  open,
  onClose,
  currentVersion,
}: ChangelogModalProps) {
  const { t } = useTranslation();
  const [data, setData] = useState<ChangelogResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);

  const load = useCallback(() => {
    setLoading(true);
    setLoadError(null);
    invoke<ChangelogResponse>("get_changelog")
      .then((response) => {
        setData(response);
      })
      .catch((e: unknown) => {
        setLoadError(e instanceof Error ? e.message : String(e));
      })
      .finally(() => {
        setLoading(false);
      });
  }, []);

  useEffect(() => {
    if (open) load();
  }, [open, load]);

  useEffect(() => {
    if (!open) return;
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape") onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const releases = data?.releases ?? [];
  const showOfflineNotice =
    data?.source === "bundled" && data.error != null && data.error !== "";

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("changelog.title")}
        className="flex w-full max-w-2xl max-h-[85vh] flex-col rounded-xl border border-slate-800 bg-slate-900 shadow-2xl"
      >
        <header className="flex items-center gap-2 border-b border-slate-800 px-5 py-4">
          <Icon name="history" size={20} className="text-amber-400" />
          <h2 className="text-base font-semibold text-slate-100">
            {t("changelog.title")}
          </h2>
          {data && (
            <span
              className={
                data.source === "remote"
                  ? "rounded-full border border-sky-500/30 bg-sky-500/15 px-2 py-0.5 text-[10px] font-medium text-sky-300"
                  : "rounded-full border border-slate-600 bg-slate-800 px-2 py-0.5 text-[10px] font-medium text-slate-300"
              }
            >
              {data.source === "remote"
                ? t("changelog.sourceRemote")
                : t("changelog.sourceBundled")}
            </span>
          )}
          <div className="ml-auto flex items-center gap-1">
            <button
              type="button"
              onClick={load}
              disabled={loading}
              title={t("changelog.refresh")}
              aria-label={t("changelog.refresh")}
              className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50"
            >
              <Icon
                name="refresh"
                size={18}
                className={loading ? "animate-spin" : undefined}
              />
            </button>
            <button
              type="button"
              onClick={onClose}
              title={t("changelog.close")}
              aria-label={t("changelog.close")}
              className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-800 hover:text-slate-200"
            >
              <Icon name="close" size={18} />
            </button>
          </div>
        </header>

        <div className="flex-1 overflow-y-auto px-5 py-4">
          {showOfflineNotice && (
            <div className="mb-3 flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs leading-relaxed text-amber-300">
              <Icon name="warning" size={16} className="mt-0.5 shrink-0" />
              <span>{t("changelog.offlineNotice")}</span>
            </div>
          )}

          {loadError ? (
            <div className="flex flex-col items-center justify-center gap-3 py-12 text-center">
              <Icon name="warning" size={36} className="text-rose-500" />
              <p className="max-w-md text-sm text-rose-300">
                {t("changelog.loadError", { error: loadError })}
              </p>
              <button
                type="button"
                onClick={load}
                className="mt-1 flex items-center gap-1.5 rounded-lg border border-slate-700 px-3 py-1.5 text-xs text-slate-300 hover:bg-slate-800"
              >
                <Icon name="refresh" size={14} />
                {t("changelog.retry")}
              </button>
            </div>
          ) : loading && !data ? (
            <div
              className="space-y-3"
              aria-busy="true"
              aria-label={t("changelog.loading")}
            >
              {Array.from({ length: 3 }, (_, i) => (
                <div
                  key={i}
                  className="h-28 animate-pulse rounded-xl border border-slate-800 bg-slate-950"
                />
              ))}
            </div>
          ) : releases.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-3 py-12 text-center">
              <Icon name="history" size={36} className="text-slate-600" />
              <p className="text-sm text-slate-500">{t("changelog.empty")}</p>
            </div>
          ) : (
            <div className="space-y-3">
              {releases.map((release) => (
                <ReleaseCard
                  key={release.version}
                  release={release}
                  isCurrent={
                    currentVersion != null &&
                    release.version === currentVersion
                  }
                />
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}