import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import Icon from "./components/Icon";

export default function App() {
  const [refreshCount, setRefreshCount] = useState(0);
  const [lastRefresh, setLastRefresh] = useState<string | null>(null);

  useEffect(() => {
    const unlistenPromise = listen("tray-refresh", () => {
      setRefreshCount((count) => count + 1);
      setLastRefresh(new Date().toLocaleTimeString());
    });
    return () => {
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  return (
    <div className="flex min-h-screen flex-col bg-slate-950 text-slate-100">
      <header className="flex items-center gap-3 border-b border-slate-800 px-6 py-4">
        <Icon name="token" size={32} className="text-amber-400" filled />
        <h1 className="text-xl font-semibold tracking-tight">TokenTray</h1>
        <span className="ml-auto flex items-center gap-4 text-slate-400">
          <Icon name="monitoring" size={22} ariaLabel="Monitoring" />
          <Icon name="refresh" size={22} ariaLabel="Refresh" />
          <Icon name="settings" size={22} ariaLabel="Settings" />
        </span>
      </header>

      <main className="flex flex-1 flex-col items-center justify-center gap-4 p-8 text-center">
        <Icon name="token" size={64} className="text-amber-400" />
        <p className="text-lg font-medium">Phase 1 scaffold is ready.</p>
        <p className="max-w-md text-sm text-slate-400">
          TokenTray tracks OpenCode token usage from your system tray. Data
          analytics, charts, and settings arrive in later phases.
        </p>
        <div className="mt-4 rounded-lg border border-slate-800 bg-slate-900 px-4 py-3 text-sm text-slate-300">
          <div className="flex items-center justify-center gap-2">
            <Icon name="refresh" size={18} className="text-emerald-400" />
            <span>
              Tray refreshes received: <strong>{refreshCount}</strong>
            </span>
          </div>
          {lastRefresh !== null && (
            <p className="mt-1 text-xs text-slate-500">
              Last refresh: {lastRefresh}
            </p>
          )}
          {!lastRefresh && (
            <p className="mt-1 text-xs text-slate-500">
              Click the tray icon to trigger a refresh event.
            </p>
          )}
        </div>
      </main>
    </div>
  );
}