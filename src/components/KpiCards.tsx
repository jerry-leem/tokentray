import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  agentNames,
  type AgentId,
  type AnalyticsSummary,
} from "../types/analytics";
import {
  formatCompactNumber,
  formatExactNumber,
  formatPercent,
  formatMeasured,
  formatTps,
  formatTtft,
} from "../utils/format";
import Icon from "./Icon";

interface KpiCardsProps {
  summary: AnalyticsSummary;
  agents?: Partial<Record<AgentId, AnalyticsSummary>>;
}

interface KpiCardProps extends KpiCardsProps {
  icon: string;
  label: string;
  value: (stats: AnalyticsSummary) => string;
  title?: string;
  sub: ReactNode;
}

function KpiCard({
  icon,
  label,
  value,
  title,
  sub,
  summary,
  agents,
}: KpiCardProps) {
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
        {value(summary)}
      </p>
      <div className="mt-1 truncate text-xs text-slate-500">{sub}</div>
      {agents && (
        <dl className="mt-3 space-y-1.5 border-t border-slate-800 pt-3 text-xs">
          {Object.entries(agents).map(([id, stats]) => {
            const detail = value(stats);
            return (
              <div
                key={id}
                className="flex items-baseline justify-between gap-2"
              >
                <dt className="shrink-0 text-slate-400">
                  {agentNames[id as AgentId]}
                </dt>
                <dd
                  className="truncate text-right tabular-nums text-slate-200"
                  title={detail}
                >
                  {detail}
                </dd>
              </div>
            );
          })}
        </dl>
      )}
    </div>
  );
}

export default function KpiCards(props: KpiCardsProps) {
  const { summary } = props;
  const { t } = useTranslation();

  return (
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-6">
      <KpiCard
        {...props}
        icon="token"
        label={t("kpi.processedTokens")}
        value={(s) =>
          formatMeasured(
            s.processedTokens,
            s.unclassified > 0,
            formatCompactNumber,
          )
        }
        title={t("kpi.processedTokensTitle", {
          processed: formatMeasured(
            summary.processedTokens,
            summary.unclassified > 0,
          ),
          total: formatExactNumber(summary.totalTokens),
        })}
        sub={
          summary.reasoning > 0
            ? t("kpi.processedTokensSubReasoning", {
                input: formatCompactNumber(summary.uncachedInput),
                output: formatCompactNumber(summary.output),
                reasoning: formatCompactNumber(summary.reasoning),
              })
            : t("kpi.processedTokensSub", {
                input: formatCompactNumber(summary.uncachedInput),
                output: formatCompactNumber(summary.output),
              })
        }
      />
      <KpiCard
        {...props}
        icon="bolt"
        label={t("kpi.cacheHitRate")}
        value={(s) =>
          s.cacheDenominator
            ? formatPercent(s.overallCacheHitRate)
            : t("kpi.noData")
        }
        title={t("kpi.cacheHitRateTitle")}
        sub={t("kpi.cacheHitRateSub", {
          cacheRead: formatExactNumber(summary.cacheNumerator),
          totalPrompt: formatExactNumber(summary.cacheDenominator),
        })}
      />
      <KpiCard
        {...props}
        icon="database"
        label={t("kpi.cachedSaved")}
        value={(s) => formatCompactNumber(s.cacheRead)}
        title={t("kpi.cachedSavedTitle", {
          count: formatExactNumber(summary.cacheRead),
        })}
        sub={t("kpi.cachedSavedSub", {
          total: formatCompactNumber(summary.totalTokens),
          count: formatMeasured(
            summary.totalRequests,
            summary.totalRequests < summary.observations,
          ),
        })}
      />
      <KpiCard
        {...props}
        icon="memory"
        label={t("kpi.topModel")}
        value={(s) => s.topModel ?? "—"}
        title={summary.topModel ?? undefined}
        sub={t("kpi.topModelSub")}
      />
      <KpiCard
        {...props}
        icon="speed"
        label={t("kpi.weightedTps")}
        value={(s) => formatTps(s.avgTps)}
        title={t("kpi.weightedTpsTitle")}
        sub={
          summary.tpsSampleCount > 0
            ? t("kpi.samples", {
                count: formatExactNumber(summary.tpsSampleCount),
              })
            : t("kpi.noData")
        }
      />
      <KpiCard
        {...props}
        icon="timer"
        label={t("kpi.ttftP50")}
        value={(s) => formatTtft(s.medianTtftMs)}
        sub={
          summary.ttftSampleCount > 0
            ? t("kpi.ttftP50Sub", {
                avg: formatTtft(summary.avgTtftMs),
                count: formatExactNumber(summary.ttftSampleCount),
              })
            : t("kpi.noData")
        }
      />
    </div>
  );
}
