import {
  Area,
  AreaChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { TooltipContentProps } from "recharts";
import { useTranslation } from "react-i18next";
import type { DailyStats } from "../types/analytics";
import { formatExactNumber, formatPercent } from "../utils/format";

function HitRateTooltip(props: Partial<TooltipContentProps<number, string>>) {
  const { t } = useTranslation();
  const { active, payload, label } = props;
  if (!active || !payload || payload.length === 0) return null;
  const row = payload[0]?.payload as DailyStats | undefined;
  return (
    <div className="rounded-lg border border-slate-700 bg-slate-900/95 px-3 py-2 text-xs shadow-xl">
      <p className="mb-1 font-semibold text-slate-200">{String(label)}</p>
      <div className="text-slate-300">
        {t("hitRateChart.hitRate")}:{" "}
        <span className="tabular-nums font-semibold text-emerald-400">
          {formatPercent(Number(payload[0]?.value ?? 0))}
        </span>
      </div>
      {row && (
        <div className="mt-1 text-slate-400">
          {t("hitRateChart.cacheReadPrompt")}{" "}
          <span className="tabular-nums">
            {formatExactNumber(row.cacheNumerator)} /{" "}
            {formatExactNumber(row.cacheDenominator)}
          </span>
        </div>
      )}
    </div>
  );
}

export default function CacheHitRateChart({ daily }: { daily: DailyStats[] }) {
  const { t } = useTranslation();
  if (!daily.some((d) => d.cacheDenominator > 0)) {
    return (
      <div className="flex h-64 items-center justify-center rounded-xl border border-slate-800 bg-slate-900 p-4 text-sm text-slate-500">
        {t("hitRateChart.empty")}
      </div>
    );
  }

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900 p-4">
      <h2 className="mb-3 text-sm font-semibold text-slate-200">
        {t("hitRateChart.title")}
      </h2>
      <div className="h-64">
        <ResponsiveContainer width="100%" height="100%">
          <AreaChart
            data={daily.map((d) => ({
              ...d,
              cacheHitRate: d.cacheDenominator ? d.cacheHitRate : null,
            }))}
            margin={{ top: 4, right: 8, left: 0, bottom: 0 }}
          >
            <defs>
              <linearGradient id="hitRateFill" x1="0" y1="0" x2="0" y2="1">
                <stop
                  offset="0%"
                  stopColor="var(--chart-green)"
                  stopOpacity={0.35}
                />
                <stop
                  offset="100%"
                  stopColor="var(--chart-green)"
                  stopOpacity={0.02}
                />
              </linearGradient>
            </defs>
            <CartesianGrid stroke="var(--color-slate-800)" vertical={false} />
            <XAxis
              dataKey="date"
              tick={{ fill: "var(--color-slate-400)", fontSize: 11 }}
              stroke="var(--color-slate-700)"
            />
            <YAxis
              domain={[0, 100]}
              tick={{ fill: "var(--color-slate-400)", fontSize: 11 }}
              stroke="var(--color-slate-700)"
              tickFormatter={(v: number) => `${v}%`}
            />
            <Tooltip content={<HitRateTooltip />} />
            <Area
              type="monotone"
              dataKey="cacheHitRate"
              name={t("hitRateChart.hitRate")}
              stroke="var(--chart-green)"
              strokeWidth={2}
              fill="url(#hitRateFill)"
            />
          </AreaChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}
