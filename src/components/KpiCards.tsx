import type { ReactNode } from "react";
import type { AnalyticsSummary } from "../types/analytics";
import {
  formatCompactNumber,
  formatExactNumber,
  formatPercent,
  formatTps,
  formatTtft,
} from "../utils/format";
import Icon from "./Icon";

interface KpiCardProps {
  icon: string;
  label: string;
  value: string;
  title?: string;
  sub: ReactNode;
}

function KpiCard({ icon, label, value, title, sub }: KpiCardProps) {
  return (
    <div
      className="rounded-xl border border-slate-800 bg-slate-900 p-4"
      title={title}
    >
      <div className="flex items-center gap-2 text-slate-400">
        <Icon name={icon} size={18} />
        <span className="truncate text-xs font-medium uppercase tracking-wide">
          {label}
        </span>
      </div>
      <p className="mt-2 truncate text-2xl font-semibold tabular-nums text-slate-100">
        {value}
      </p>
      <div className="mt-1 truncate text-xs text-slate-500">{sub}</div>
    </div>
  );
}

export default function KpiCards({ summary }: { summary: AnalyticsSummary }) {
  const inputTokens =
    summary.uncachedInput + summary.cacheRead + summary.cacheWrite;

  return (
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-6">
      <KpiCard
        icon="token"
        label="Total Tokens"
        value={formatCompactNumber(summary.totalTokens)}
        title={`${formatExactNumber(summary.totalTokens)} tokens`}
        sub={
          <>
            In {formatCompactNumber(inputTokens)} · Out{" "}
            {formatCompactNumber(summary.output)} · Reasoning{" "}
            {formatCompactNumber(summary.reasoning)}
          </>
        }
      />
      <KpiCard
        icon="bolt"
        label="KV Cache Hit Rate"
        value={formatPercent(summary.overallCacheHitRate)}
        title="Overall KV Cache Hit Rate"
        sub={`${formatExactNumber(summary.cacheRead)} / ${formatExactNumber(
          summary.totalPromptTokens,
        )} prompt tokens`}
      />
      <KpiCard
        icon="database"
        label="Cached Tokens Saved"
        value={formatCompactNumber(summary.cacheRead)}
        title={`${formatExactNumber(summary.cacheRead)} cache-read tokens`}
        sub={`${formatExactNumber(summary.totalRequests)} requests`}
      />
      <KpiCard
        icon="memory"
        label="Top Used Model"
        value={summary.topModel ?? "—"}
        title={summary.topModel ?? undefined}
        sub="by total tokens"
      />
      <KpiCard
        icon="speed"
        label="Avg TPS"
        value={formatTps(summary.avgTps)}
        sub={
          summary.tpsSampleCount > 0
            ? `${formatExactNumber(summary.tpsSampleCount)} samples`
            : "No data"
        }
      />
      <KpiCard
        icon="timer"
        label="Avg TTFT"
        value={formatTtft(summary.avgTtftMs)}
        sub={
          summary.ttftSampleCount > 0
            ? `${formatExactNumber(summary.ttftSampleCount)} samples`
            : "No data"
        }
      />
    </div>
  );
}