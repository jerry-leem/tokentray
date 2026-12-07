import {
  Bar,
  BarChart,
  CartesianGrid,
  Legend,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { TooltipContentProps } from "recharts";
import { useTranslation } from "react-i18next";
import type { DailyStats } from "../types/analytics";
import { formatCompactNumber, formatExactNumber } from "../utils/format";

const STACKS: Array<{ key: keyof DailyStats; labelKey: string; color: string }> =
  [
    { key: "uncachedInput", labelKey: "tokenUsageChart.uncachedInput", color: "#38bdf8" },
    { key: "cacheRead", labelKey: "tokenUsageChart.cacheRead", color: "#34d399" },
    { key: "cacheWrite", labelKey: "tokenUsageChart.cacheWrite", color: "#f59e0b" },
    { key: "output", labelKey: "tokenUsageChart.output", color: "#a78bfa" },
    { key: "reasoning", labelKey: "tokenUsageChart.reasoning", color: "#f472b6" },
  ];

function UsageTooltip(props: Partial<TooltipContentProps<number, string>>) {
  const { t } = useTranslation();
  const { active, payload, label } = props;
  if (!active || !payload || payload.length === 0) return null;
  const row = payload[0]?.payload as DailyStats | undefined;
  return (
    <div className="rounded-lg border border-slate-700 bg-slate-900/95 px-3 py-2 text-xs shadow-xl">
      <p className="mb-1 font-semibold text-slate-200">{String(label)}</p>
      {payload.map((entry) => (
        <div key={String(entry.dataKey)} className="flex items-center gap-2">
          <span
            className="inline-block h-2 w-2 rounded-sm"
            style={{ background: entry.color }}
          />
          <span className="text-slate-400">{entry.name}:</span>
          <span className="tabular-nums text-slate-200">
            {formatExactNumber(Number(entry.value ?? 0))}
          </span>
        </div>
      ))}
      {row && (
        <div className="mt-1 border-t border-slate-700 pt-1 text-slate-300">
          {t("tokenUsageChart.total")}{" "}
          <span className="tabular-nums font-semibold">
            {formatExactNumber(row.totalTokens)}
          </span>
        </div>
      )}
    </div>
  );
}

export default function TokenUsageChart({ daily }: { daily: DailyStats[] }) {
  const { t } = useTranslation();
  if (daily.length === 0) {
    return (
      <div className="flex h-64 items-center justify-center rounded-xl border border-slate-800 bg-slate-900 p-4 text-sm text-slate-500">
        {t("tokenUsageChart.empty")}
      </div>
    );
  }

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900 p-4">
      <h2 className="mb-3 text-sm font-semibold text-slate-200">
        {t("tokenUsageChart.title")}
      </h2>
      <div className="h-64">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={daily} margin={{ top: 4, right: 8, left: 0, bottom: 0 }}>
            <CartesianGrid stroke="#1e293b" vertical={false} />
            <XAxis
              dataKey="date"
              tick={{ fill: "#94a3b8", fontSize: 11 }}
              stroke="#334155"
            />
            <YAxis
              tick={{ fill: "#94a3b8", fontSize: 11 }}
              stroke="#334155"
              tickFormatter={(v: number) => formatCompactNumber(v)}
            />
            <Tooltip
              content={<UsageTooltip />}
              cursor={{ fill: "rgba(148, 163, 184, 0.08)" }}
            />
            <Legend wrapperStyle={{ fontSize: 12, color: "#94a3b8" }} />
            {STACKS.map((stack) => (
              <Bar
                key={stack.key}
                dataKey={stack.key}
                name={t(stack.labelKey)}
                stackId="tokens"
                fill={stack.color}
              />
            ))}
          </BarChart>
        </ResponsiveContainer>
      </div>
    </div>
  );
}