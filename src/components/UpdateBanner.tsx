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
  onOpenSettings: () => void;
  onDismiss: () => void;
}

export default function UpdateBanner({
  status,
  version,
  onOpenSettings,
  onDismiss,
}: UpdateBannerProps) {
  const { t } = useTranslation();

  // Everything else (idle, checking, up-to-date, error) is handled in Settings.
  if (status !== "available" && status !== "downloading") {
    return null;
  }

  const downloading = status === "downloading";
  return (
    <div className="rounded-xl border border-amber-500/40 bg-amber-950/40 px-4 py-3">
      <div className="flex items-center gap-3">
        <Icon
          name={downloading ? "progress_activity" : "upgrade"}
          size={20}
          className={
            downloading
              ? "shrink-0 animate-spin text-amber-400"
              : "shrink-0 text-amber-400"
          }
        />
        <span className="flex-1 text-sm font-medium text-amber-200">
          {downloading
            ? t("updater.downloading")
            : t("updater.availableTitle", { version: version ?? "" })}
        </span>
        <button
          type="button"
          onClick={onOpenSettings}
          className="flex shrink-0 items-center gap-1.5 rounded-lg bg-amber-400 px-3 py-1.5 text-xs font-medium text-slate-950 hover:bg-amber-300"
        >
          <Icon name="settings" size={14} />
          {t("updater.updateInSettings")}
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
    </div>
  );
}