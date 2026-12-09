import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { agentNames, type AnalyticsReport } from "../types/analytics";
import Icon from "./Icon";

export default function ExcelExport({
  report,
}: {
  report: AnalyticsReport | null;
}) {
  const { t } = useTranslation();
  const [saving, setSaving] = useState(false);
  const [result, setResult] = useState<
    { saved: true } | { error: string } | null
  >(null);

  async function save() {
    if (!report || saving) return;
    setSaving(true);
    setResult(null);
    try {
      const saved = await invoke<boolean>("export_excel", {
        report,
        labels: {
          agentSheet: t("agents.title"),
          rawSheet: "agy",
          filterSheet: t("agents.filter"),
          agentHeaders: [
            t("agents.agent"),
            t("modelBreakdown.totalWithCache"),
            t("modelBreakdown.requests"),
            t("agents.observations"),
            t("agents.cost"),
            t("kpi.cacheHitRate"),
            t("perfChart.weightedTps"),
            t("perfChart.medianTtft") + " (ms)",
            t("agents.status"),
            ...[
              "agents.cost",
              "kpi.cacheHitRate",
              "perfChart.weightedTps",
              "perfChart.medianTtft",
            ].map((k) => t(k) + " · " + t("agents.samples")),
          ],
          rawHeaders: [
            "excel.date",
            "modelBreakdown.model",
            "agents.input",
            "tokenUsageChart.cacheRead",
            "tokenUsageChart.output",
          ].map((k) => t(k)),
          filterRows: [
            [
              t("agents.agent"),
              report.filter.agentId
                ? agentNames[report.filter.agentId]
                : t("agents.all"),
            ],
            [
              t("controls.modelFilter"),
              report.filter.modelKey ?? t("controls.allModels"),
            ],
            [t("range.startDate"), report.filter.startDate ?? ""],
            [t("range.endDate"), report.filter.endDate ?? ""],
            [t("kpi.cacheHitRate"), t("agents.formula")],
            ...(report.rawUsage.length ? [["agy", t("agents.rawTitle")]] : []),
          ],
          sourceLabels: report.sources.map(
            (s) =>
              t("agents." + s.status) +
              (s.errors || s.excluded
                ? " · " +
                  t("agents.diagnostics", {
                    errors: s.errors,
                    excluded: s.excluded,
                  })
                : ""),
          ),
          charts: t("excel.charts"),
          daily: t("excel.daily"),
          models: t("excel.models"),
          titles: [
            t("tokenUsageChart.title"),
            t("hitRateChart.title"),
            t("perfChart.title"),
            t("modelBreakdown.title"),
          ],
          noPerformance: t("perfChart.empty"),
          dailyHeaders: [
            t("excel.date"),
            t("tokenUsageChart.uncachedInput"),
            t("tokenUsageChart.cacheRead"),
            t("tokenUsageChart.cacheWrite"),
            t("tokenUsageChart.output"),
            t("tokenUsageChart.reasoning"),
            t("modelBreakdown.totalWithCache"),
            t("excel.totalPrompt"),
            t("hitRateChart.hitRate"),
            t("perfChart.weightedTps"),
            t("perfChart.medianTtft") + " (ms)",
            t("perfChart.avgTtft") + " (ms)",
            t("excel.tpsSamples"),
            t("excel.ttftSamples"),
            t("agents.unclassified"),
          ],
          modelHeaders: [
            t("modelBreakdown.model"),
            t("modelBreakdown.share"),
            t("modelBreakdown.processed"),
            t("modelBreakdown.totalWithCache"),
            t("modelBreakdown.requests"),
            t("modelBreakdown.avgCacheHit"),
            t("modelBreakdown.avgTps"),
            t("modelBreakdown.ttftP50") + " (ms)",
            t("perfChart.avgTtft") + " (ms)",
          ],
        },
      });
      if (saved) setResult({ saved: true });
    } catch (error) {
      setResult({
        error: error instanceof Error ? error.message : String(error),
      });
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <button
        type="button"
        onClick={() => void save()}
        disabled={!report || saving}
        aria-label={saving ? t("excel.saving") : t("excel.button")}
        title={saving ? t("excel.saving") : t("excel.button")}
        className="flex items-center gap-1.5 rounded-lg border border-slate-800 bg-slate-900 p-2 text-xs font-medium text-slate-300 hover:bg-slate-800 hover:text-slate-200 focus-visible:outline-amber-400 disabled:opacity-50"
      >
        <Icon name={saving ? "hourglass_empty" : "download"} size={18} />
        Excel
      </button>
      {result && (
        <span
          role="status"
          className={
            "error" in result
              ? "text-xs text-rose-300"
              : "text-xs text-emerald-300"
          }
        >
          {"error" in result
            ? t("excel.failed", { error: result.error })
            : t("excel.saved")}
        </span>
      )}
    </>
  );
}
