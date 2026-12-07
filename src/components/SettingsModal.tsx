import { useEffect, useState } from "react";
import type { DataSourceInfo } from "../types/analytics";
import Icon from "./Icon";

interface SettingsModalProps {
  source: DataSourceInfo | null;
  customPath: string | null;
  onClose: () => void;
  /** Saves the new custom path (or `null` for default) and refreshes data. */
  onSave: (customPath: string | null) => Promise<void>;
}

const KIND_LABELS: Record<DataSourceInfo["kind"], string> = {
  sqlite: "SQLite",
  legacyJson: "Legacy JSON",
  none: "No Data Source",
};

export default function SettingsModal({
  source,
  customPath,
  onClose,
  onSave,
}: SettingsModalProps) {
  const [value, setValue] = useState(customPath ?? "");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key === "Escape" && !saving) onClose();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose, saving]);

  async function handleSave(path: string | null) {
    setSaving(true);
    setError(null);
    try {
      await onSave(path);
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
        aria-label="Settings"
        className="w-full max-w-lg rounded-xl border border-slate-800 bg-slate-900 p-6 shadow-2xl"
      >
        <div className="mb-4 flex items-center gap-2">
          <Icon name="settings" size={20} className="text-amber-400" />
          <h2 className="text-base font-semibold text-slate-100">Settings</h2>
          <button
            type="button"
            onClick={onClose}
            disabled={saving}
            className="ml-auto rounded-lg p-1 text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50"
            aria-label="Close settings"
          >
            <Icon name="close" size={18} />
          </button>
        </div>

        <section className="mb-5 rounded-lg border border-slate-800 bg-slate-950 p-3 text-sm">
          <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
            Current Data Source
          </p>
          <dl className="space-y-1">
            <div className="flex gap-2">
              <dt className="w-28 shrink-0 text-slate-500">Kind</dt>
              <dd className="text-slate-200">
                {source ? KIND_LABELS[source.kind] : "—"}
              </dd>
            </div>
            <div className="flex gap-2">
              <dt className="w-28 shrink-0 text-slate-500">Path</dt>
              <dd
                className="truncate text-slate-200"
                title={source?.path ?? undefined}
              >
                {source?.path ?? "not found"}
              </dd>
            </div>
            <div className="flex gap-2">
              <dt className="w-28 shrink-0 text-slate-500">Resolved from</dt>
              <dd className="text-slate-200">
                {source?.resolvedFrom ?? "—"}
              </dd>
            </div>
          </dl>
        </section>

        <label
          htmlFor="custom-path"
          className="mb-1 block text-sm font-medium text-slate-300"
        >
          Custom OpenCode DB path
        </label>
        <input
          id="custom-path"
          type="text"
          value={value}
          onChange={(e) => setValue(e.target.value)}
          disabled={saving}
          placeholder="~/.local/share/opencode/opencode.db or data directory"
          className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-600 focus:border-amber-400 focus:outline-none disabled:opacity-50"
        />
        <p className="mt-1.5 text-xs leading-relaxed text-slate-500">
          Points at an OpenCode SQLite database file or a data directory. Leave
          empty to auto-detect: <code>OPENCODE_DB</code> →{" "}
          <code>OPENCODE_DATA</code> → default OS location → legacy JSON
          storage.
        </p>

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
              void handleSave(null);
            }}
            disabled={saving}
            className="flex items-center gap-1.5 rounded-lg border border-slate-700 px-3 py-2 text-sm text-slate-300 hover:bg-slate-800 disabled:opacity-50"
          >
            <Icon name="restart_alt" size={16} />
            Reset to Default
          </button>
          <div className="ml-auto flex gap-2">
            <button
              type="button"
              onClick={onClose}
              disabled={saving}
              className="rounded-lg px-3 py-2 text-sm text-slate-400 hover:bg-slate-800 hover:text-slate-200 disabled:opacity-50"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => void handleSave(value.trim() || null)}
              disabled={saving}
              className="flex items-center gap-1.5 rounded-lg bg-amber-400 px-4 py-2 text-sm font-medium text-slate-950 hover:bg-amber-300 disabled:opacity-50"
            >
              <Icon name={saving ? "progress_activity" : "save"} size={16} />
              {saving ? "Saving…" : "Save"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}