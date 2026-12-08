import {
  CartesianGrid,
  ComposedChart,
  Legend,
  Line,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { TooltipContentProps } from "recharts";
import { useTranslation } from "react-i18next";
import type { DailyStats } from "../types/analytics";
import { formatExactNumber, formatTps, formatTtft } from "../utils/format";
import Icon from "./Icon";

function PerfTooltip(props: Partial<TooltipContentProps<number, string>>) {
  const { t } = useTranslation();
  const { active, payload, label } = props;
  if (!active || !payload || payload.length === 0) return null;
  const row = payload[0]?.payload as DailyStats | undefined;
  return (
    <div className="rounded-lg border border-slate-700 bg-slate-900/95 px-3 py-2 text-xs shadow-xl">
      <p className="mb-1 font-semibold text-slate-200">{String(label)}</p>
      {payload.map((entry) => {
        const value =
          typeof entry.value === "number" ? entry.value : null;
        const text =
          entry.dataKey === "avgTps" ? formatTps(value) : formatTtft(value);
        return (
          <div key={String(entry.dataKey)} className="flex items-center gap-2">
            <span
              className="inline-block h-2 w-2 rounded-sm"
              style={{ background: entry.color }}
            />
            <span className="text-slate-400">{entry.name}:</span>
            <span className="tabular-nums text-slate-200">{text}</span>
          </div>
        );
      })}
      {row && row.avgTtftMs !== null && (
        <div className="flex items-center gap-2">
          <span
            className="inline-block h-2 w-2 rounded-sm"
            style={{ background: "transparent" }}
          />
          <span className="text-slate-400">{t("perfChart.avgTtft")}:</span>
          <span className="tabular-nums text-slate-200">
            {formatTtft(row.avgTtftMs)}
          </span>
        </div>
      )}
      {row && (
        <div className="mt-1 border-t border-slate-700 pt-1 text-slate-400">
          {t("perfChart.samples", {
            tps: formatExactNumber(row.tpsSampleCount),
            ttft: formatExactNumber(row.ttftSampleCount),
          })}
        </div>
      )}
    </div>
  );
}

export default function PerformanceChart({ daily }: { daily: DailyStats[] }) {
  const { t } = useTranslation();
  const hasPerfData = daily.some(
    (day) => day.tpsSampleCount > 0 || day.ttftSampleCount > 0,
  );

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900 p-4">
      <h2 className="mb-1 text-sm font-semibold text-slate-200">
        {t("perfChart.title")}
      </h2>
      <p className="mb-3 flex items-start gap-1.5 text-xs leading-relaxed text-slate-500">
        <Icon name="info" size={14} className="mt-0.5 shrink-0" />
        <span>{t("perfChart.note")}</span>
      </p>
      {!hasPerfData ? (
        <div className="flex h-64 items-center justify-center text-sm text-slate-500">
          {t("perfChart.empty")}
        </div>
      ) : (
        <div className="h-64">
          <ResponsiveContainer width="100%" height="100%">
            <ComposedChart
              data={daily}
              margin={{ top: 4, right: 8, left: 0, bottom: 0 }}
            >
              <CartesianGrid stroke="#1e293b" vertical={false} />
              <XAxis
                dataKey="date"
                tick={{ fill: "#94a3b8", fontSize: 11 }}
                stroke="#334155"
              />
              <YAxis
                yAxisId="tps"
                tick={{ fill: "#94a3b8", fontSize: 11 }}
                stroke="#334155"
              />
              <YAxis
                yAxisId="ttft"
                orientation="right"
                tick={{ fill: "#94a3b8", fontSize: 11 }}
                stroke="#334155"
              />
              <Tooltip content={<PerfTooltip />} />
              <Legend wrapperStyle={{ fontSize: 12, color: "#94a3b8" }} />
              <Line
                yAxisId="tps"
                type="monotone"
                dataKey="avgTps"
                name={t("perfChart.weightedTps")}
                stroke="#38bdf8"
                strokeWidth={2}
                dot={false}
                connectNulls={false}
              />
              <Line
                yAxisId="ttft"
                type="monotone"
                dataKey="medianTtftMs"
                name={t("perfChart.medianTtft")}
                stroke="#f59e0b"
                strokeWidth={2}
                dot={false}
                connectNulls={false}
              />
            </ComposedChart>
          </ResponsiveContainer>
        </div>
      )}
    </div>
  );
}