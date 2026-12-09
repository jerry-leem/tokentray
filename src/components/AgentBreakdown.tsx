import { useState } from "react";
import { useTranslation } from "react-i18next";
import { agentNames, type AnalyticsReport } from "../types/analytics";
import {
  formatExactNumber,
  formatPercent,
  formatTps,
  formatTtft,
} from "../utils/format";

export default function AgentBreakdown({
  report,
}: {
  report: AnalyticsReport;
}) {
  const { t } = useTranslation();
  const [showRaw, setShowRaw] = useState(false);
  const headings = [
    "agents.agent",
    "agents.status",
    "modelBreakdown.totalWithCache",
    "modelBreakdown.requests",
    "agents.cost",
    "kpi.cacheHitRate",
    "perfChart.weightedTps",
    "perfChart.medianTtft",
  ];
  return (
    <section className="rounded-xl border border-slate-800 bg-slate-900 p-4">
      <h2 className="mb-3 text-sm font-semibold">{t("agents.title")}</h2>
      <div className="overflow-x-auto">
        <table className="w-full whitespace-nowrap text-left text-xs tabular-nums">
          <thead className="text-slate-400">
            <tr>
              {headings.map((h) => (
                <th key={h} className="px-2 py-2 font-medium">
                  {t(h)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {report.sources
              .filter(
                (s) =>
                  !report.filter.agentId || s.agentId === report.filter.agentId,
              )
              .map((s) => {
                const a = report.agents.find(
                  (row) => row.agentId === s.agentId,
                );
                const coverage = (count: number) =>
                  a ? count + " / " + a.observations : "—";
                return (
                  <tr key={s.agentId} className="border-t border-slate-800">
                    <th className="p-2">{agentNames[s.agentId]}</th>
                    <td className="p-2">
                      {t("agents." + s.status)}
                      {(s.errors > 0 || s.excluded > 0) && (
                        <div className="text-amber-400">
                          {t("agents.diagnostics", {
                            errors: s.errors,
                            excluded: s.excluded,
                          })}
                        </div>
                      )}
                    </td>
                    <td className="p-2">
                      {a ? formatExactNumber(a.totalTokens) : "—"}
                    </td>
                    <td className="p-2">{coverage(a?.requests ?? 0)}</td>
                    <td className="p-2">
                      {a?.costSamples
                        ? a.knownCost.toLocaleString(undefined, {
                            maximumFractionDigits: 6,
                          })
                        : "—"}{" "}
                      {a && (
                        <div className="text-slate-400">
                          {coverage(a.costSamples)}
                        </div>
                      )}
                    </td>
                    {[
                      {
                        label:
                          a?.cacheHitRate == null
                            ? "—"
                            : formatPercent(a.cacheHitRate),
                        samples: a?.cacheSamples,
                      },
                      {
                        label: formatTps(a?.avgTps ?? null),
                        samples: a?.tpsSamples,
                      },
                      {
                        label: formatTtft(a?.medianTtftMs ?? null),
                        samples: a?.ttftSamples,
                      },
                    ].map((metric, i) => (
                      <td className="p-2" key={i}>
                        {metric.label}
                        {a && (
                          <div className="text-slate-400">
                            {coverage(metric.samples ?? 0)}
                          </div>
                        )}
                      </td>
                    ))}
                  </tr>
                );
              })}
          </tbody>
        </table>
      </div>
      <p className="mt-2 text-xs text-slate-400">
        {t("agents.coverage")} · {t("agents.formula")}
      </p>
      {report.rawUsage.length > 0 && (
        <details
          className="mt-3 text-xs"
          onToggle={(e) => setShowRaw(e.currentTarget.open)}
        >
          <summary className="cursor-pointer py-1">
            {t("agents.rawTitle")} ({formatExactNumber(report.rawUsage.length)})
          </summary>
          {showRaw && (
            <div className="max-h-64 overflow-auto">
              <table className="w-full text-left tabular-nums">
                <thead>
                  <tr>
                    {[
                      "excel.date",
                      "modelBreakdown.model",
                      "agents.input",
                      "tokenUsageChart.cacheRead",
                      "tokenUsageChart.output",
                    ].map((h) => (
                      <th className="p-2" key={h}>
                        {t(h)}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {report.rawUsage.map((row, i) => (
                    <tr key={i} className="border-t border-slate-800">
                      {[
                        row.date,
                        row.modelId,
                        row.input,
                        row.cacheRead,
                        row.output,
                      ].map((v, j) => (
                        <td className="p-2" key={j}>
                          {v ?? "—"}
                        </td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </details>
      )}
    </section>
  );
}
