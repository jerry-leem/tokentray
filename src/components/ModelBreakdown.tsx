import {
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import type { TooltipContentProps } from "recharts";
import type { ModelStats } from "../types/analytics";
import {
  formatCompactNumber,
  formatExactNumber,
  formatPercent,
  formatTps,
  formatTtft,
} from "../utils/format";

const BAR_COLOR = "#38bdf8";

function truncateKey(key: string, max = 26): string {
  return key.length > max ? `${key.slice(0, max - 1)}…` : key;
}

function ModelBarTooltip(props: Partial<TooltipContentProps<number, string>>) {
  const { active, payload, label } = props;
  if (!active || !payload || payload.length === 0) return null;
  const row = payload[0]?.payload as ModelStats | undefined;
  return (
    <div className="rounded-lg border border-slate-700 bg-slate-900/95 px-3 py-2 text-xs shadow-xl">
      <p className="mb-1 font-semibold text-slate-200">{String(label)}</p>
      <div className="text-slate-300">
        Share:{" "}
        <span className="tabular-nums font-semibold text-sky-400">
          {formatPercent(Number(payload[0]?.value ?? 0))}
        </span>
      </div>
      {row && (
        <div className="mt-1 text-slate-400">
          Total:{" "}
          <span className="tabular-nums">
            {formatExactNumber(row.totalTokens)} tokens
          </span>
        </div>
      )}
    </div>
  );
}

export default function ModelBreakdown({ models }: { models: ModelStats[] }) {
  if (models.length === 0) {
    return (
      <div className="flex h-40 items-center justify-center rounded-xl border border-slate-800 bg-slate-900 p-4 text-sm text-slate-500">
        No model usage data for the selected range.
      </div>
    );
  }

  const top = models.slice(0, 8);
  const chartHeight = Math.max(180, top.length * 36 + 24);

  return (
    <div className="rounded-xl border border-slate-800 bg-slate-900 p-4">
      <h2 className="mb-3 text-sm font-semibold text-slate-200">
        Model Usage Breakdown
      </h2>

      <div style={{ height: chartHeight }}>
        <ResponsiveContainer width="100%" height="100%">
          <BarChart
            data={top}
            layout="vertical"
            margin={{ top: 4, right: 16, left: 8, bottom: 4 }}
          >
            <CartesianGrid stroke="#1e293b" horizontal={false} />
            <XAxis
              type="number"
              domain={[0, 100]}
              tick={{ fill: "#94a3b8", fontSize: 11 }}
              stroke="#334155"
              tickFormatter={(v: number) => `${v}%`}
            />
            <YAxis
              type="category"
              dataKey="modelKey"
              width={170}
              tick={{ fill: "#94a3b8", fontSize: 11 }}
              stroke="#334155"
              tickFormatter={(v: string) => truncateKey(v)}
            />
            <Tooltip
              content={<ModelBarTooltip />}
              cursor={{ fill: "rgba(148, 163, 184, 0.08)" }}
            />
            <Bar
              dataKey="sharePercent"
              name="Token Share"
              fill={BAR_COLOR}
              radius={[0, 4, 4, 0]}
            />
          </BarChart>
        </ResponsiveContainer>
      </div>

      <div className="mt-4 overflow-x-auto">
        <table className="w-full text-sm">
          <thead>
            <tr className="border-b border-slate-700 text-left text-xs uppercase tracking-wide text-slate-500">
              <th className="py-2 pr-3 font-medium">Model</th>
              <th className="py-2 pr-3 font-medium">Share</th>
              <th className="py-2 pr-3 text-right font-medium">Total Tokens</th>
              <th className="py-2 pr-3 text-right font-medium">Requests</th>
              <th className="py-2 pr-3 text-right font-medium">Avg Cache Hit</th>
              <th className="py-2 pr-3 text-right font-medium">Avg TPS</th>
              <th className="py-2 text-right font-medium">Avg TTFT</th>
            </tr>
          </thead>
          <tbody>
            {models.map((model) => (
              <tr
                key={model.modelKey}
                className="border-b border-slate-800 last:border-b-0"
              >
                <td
                  className="max-w-56 truncate py-2 pr-3 text-slate-200"
                  title={model.modelKey}
                >
                  {model.modelKey}
                </td>
                <td className="py-2 pr-3">
                  <div className="flex items-center gap-2">
                    <span className="w-12 shrink-0 tabular-nums text-slate-300">
                      {formatPercent(model.sharePercent)}
                    </span>
                    <span className="h-1.5 w-20 shrink-0 overflow-hidden rounded-full bg-slate-800">
                      <span
                        className="block h-full rounded-full bg-sky-400"
                        style={{ width: `${Math.min(100, model.sharePercent)}%` }}
                      />
                    </span>
                  </div>
                </td>
                <td
                  className="py-2 pr-3 text-right tabular-nums text-slate-300"
                  title={formatExactNumber(model.totalTokens)}
                >
                  {formatCompactNumber(model.totalTokens)}
                </td>
                <td className="py-2 pr-3 text-right tabular-nums text-slate-300">
                  {formatExactNumber(model.requestCount)}
                </td>
                <td className="py-2 pr-3 text-right tabular-nums text-slate-300">
                  {formatPercent(model.cacheHitRate)}
                </td>
                <td className="py-2 pr-3 text-right tabular-nums text-slate-300">
                  {formatTps(model.avgTps)}
                </td>
                <td className="py-2 text-right tabular-nums text-slate-300">
                  {formatTtft(model.avgTtftMs)}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}