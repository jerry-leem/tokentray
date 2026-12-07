import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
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
  const { t } = useTranslation();
  const inputTokens =
    summary.uncachedInput + summary.cacheRead + summary.cacheWrite;

  return (
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-6">
      <KpiCard
        icon="token"
        label={t("kpi.totalTokens")}
        value={formatCompactNumber(summary.totalTokens)}
        title={t("kpi.totalTokensTitle", {
          count: formatExactNumber(summary.totalTokens),
        })}
        sub={t("kpi.totalTokensSub", {
          input: formatCompactNumber(inputTokens),
          output: formatCompactNumber(summary.output),
          reasoning: formatCompactNumber(summary.reasoning),
        })}
      />
      <KpiCard
        icon="bolt"
        label={t("kpi.cacheHitRate")}
        value={formatPercent(summary.overallCacheHitRate)}
        title={t("kpi.cacheHitRateTitle")}
        sub={t("kpi.cacheHitRateSub", {
          cacheRead: formatExactNumber(summary.cacheRead),
          totalPrompt: formatExactNumber(summary.totalPromptTokens),
        })}
      />
      <KpiCard
        icon="database"
        label={t("kpi.cachedSaved")}
        value={formatCompactNumber(summary.cacheRead)}
        title={t("kpi.cachedSavedTitle", {
          count: formatExactNumber(summary.cacheRead),
        })}
        sub={t("kpi.cachedSavedRequests", {
          count: formatExactNumber(summary.totalRequests),
        })}
      />
      <KpiCard
        icon="memory"
        label={t("kpi.topModel")}
        value={summary.topModel ?? "—"}
        title={summary.topModel ?? undefined}
        sub={t("kpi.topModelSub")}
      />
      <KpiCard
        icon="speed"
        label={t("kpi.avgTps")}
        value={formatTps(summary.avgTps)}
        sub={
          summary.tpsSampleCount > 0
            ? t("kpi.samples", {
                count: formatExactNumber(summary.tpsSampleCount),
              })
            : t("kpi.noData")
        }
      />
      <KpiCard
        icon="timer"
        label={t("kpi.avgTtft")}
        value={formatTtft(summary.avgTtftMs)}
        sub={
          summary.ttftSampleCount > 0
            ? t("kpi.samples", {
                count: formatExactNumber(summary.ttftSampleCount),
              })
            : t("kpi.noData")
        }
      />
    </div>
  );
}