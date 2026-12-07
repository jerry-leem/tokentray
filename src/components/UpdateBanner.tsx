import { useTranslation } from "react-i18next";
import Icon from "./Icon";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "available"
  | "up-to-date"
  | "downloading"
  | "error";

interface UpdateBannerProps {
  status: UpdateStatus;
  version: string | null;
  notes: string | null;
  /** Download percentage 0–100, or `null` when indeterminate. */
  progress: number | null;
  error: string | null;
  onInstall: () => void;
  onRetry: () => void;
  onDismiss: () => void;
}

export default function UpdateBanner({
  status,
  version,
  notes,
  progress,
  error,
  onInstall,
  onRetry,
  onDismiss,
}: UpdateBannerProps) {
  const { t } = useTranslation();

  if (status === "idle" || status === "checking") {
    return null;
  }

  if (status === "up-to-date") {
    return (
      <div className="flex items-center gap-3 rounded-xl border border-emerald-800 bg-emerald-950/60 px-4 py-3 text-sm text-emerald-300">
        <Icon
          name="check_circle"
          size={18}
          className="shrink-0 text-emerald-400"
        />
        <span className="flex-1">{t("updater.upToDate")}</span>
        <button
          type="button"
          onClick={onDismiss}
          aria-label={t("updater.dismiss")}
          className="shrink-0 rounded-lg p-1 text-emerald-400/80 hover:bg-emerald-900/40 hover:text-emerald-200"
        >
          <Icon name="close" size={16} />
        </button>
      </div>
    );
  }

  if (status === "error") {
    return (
      <div className="flex items-center gap-3 rounded-xl border border-rose-900 bg-rose-950/60 px-4 py-3 text-sm text-rose-300">
        <Icon name="warning" size={18} className="shrink-0 text-rose-400" />
        <span className="flex-1">
          {t("updater.errorMessage", { error: error ?? "" })}
        </span>
        <button
          type="button"
          onClick={onRetry}
          className="shrink-0 rounded-lg border border-rose-800 px-3 py-1.5 hover:bg-rose-900/40"
        >
          {t("state.retry")}
        </button>
        <button
          type="button"
          onClick={onDismiss}
          aria-label={t("updater.dismiss")}
          className="shrink-0 rounded-lg p-1 text-rose-400/80 hover:bg-rose-900/40 hover:text-rose-200"
        >
          <Icon name="close" size={16} />
        </button>
      </div>
    );
  }

  // status is "available" or "downloading"
  const downloading = status === "downloading";
  return (
    <div className="rounded-xl border border-amber-500/40 bg-amber-950/40 px-4 py-3">
      <div className="flex items-center gap-3">
        <Icon name="upgrade" size={20} className="shrink-0 text-amber-400" />
        <span className="flex-1 text-sm font-medium text-amber-200">
          {t("updater.availableTitle", { version: version ?? "" })}
        </span>
        <button
          type="button"
          onClick={onInstall}
          disabled={downloading}
          className="flex shrink-0 items-center gap-1.5 rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-medium text-slate-950 hover:bg-amber-300 disabled:opacity-60"
        >
          <Icon
            name={downloading ? "progress_activity" : "upgrade"}
            size={14}
            className={downloading ? "animate-spin" : undefined}
          />
          {downloading
            ? t("updater.downloading")
            : t("updater.updateAndRestart")}
        </button>
        <button
          type="button"
          onClick={onDismiss}
          disabled={downloading}
          aria-label={t("updater.dismiss")}
          className="shrink-0 rounded-lg p-1 text-amber-300/70 hover:bg-amber-900/40 hover:text-amber-200 disabled:opacity-40"
        >
          <Icon name="close" size={16} />
        </button>
      </div>

      {notes && notes.trim() && (
        <p className="mt-2 max-h-32 overflow-y-auto whitespace-pre-wrap pl-8 text-xs text-slate-300">
          {notes}
        </p>
      )}

      {downloading && (
        <div className="mt-2 pl-8">
          <div className="h-1.5 overflow-hidden rounded-full bg-amber-900/60">
            <div
              className={
                progress !== null
                  ? "h-full rounded-full bg-amber-400 transition-all"
                  : "h-full w-full animate-pulse rounded-full bg-amber-400/60"
              }
              style={progress !== null ? { width: `${progress}%` } : undefined}
            />
          </div>
          <p className="mt-1 text-xs text-amber-300/80">
            {progress !== null
              ? t("updater.downloadingProgress", { percent: progress })
              : t("updater.downloading")}
          </p>
        </div>
      )}
    </div>
  );
}