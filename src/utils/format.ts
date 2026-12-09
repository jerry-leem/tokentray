import type { DateRangePreset } from "../types/analytics";

function trimOneDecimal(value: number): string {
  const text = value.toFixed(1);
  return text.endsWith(".0") ? text.slice(0, -2) : text;
}

/** Compact display for large token counts: `1.2M`, `45.3K`, `820`. */
export function formatCompactNumber(value: number): string {
  const abs = Math.abs(value);
  if (abs >= 1e9) return `${trimOneDecimal(value / 1e9)}B`;
  if (abs >= 1e6) return `${trimOneDecimal(value / 1e6)}M`;
  if (abs >= 1e3) return `${trimOneDecimal(value / 1e3)}K`;
  return String(Math.round(value));
}

/** Full digit-grouped display, e.g. `1,234,567`. */
export function formatExactNumber(value: number): string {
  return value.toLocaleString();
}

/** Display a known subtotal when some of the observations lack this measure. */
export function formatMeasured(
  value: number,
  partial: boolean,
  format = formatExactNumber,
): string {
  if (!partial) return format(value);
  return value ? "≥" + format(value) : "—";
}

export function formatPercent(value: number, digits = 1): string {
  return `${value.toFixed(digits)}%`;
}

/** `42.5 tok/s`, or an em dash when there are no samples. */
export function formatTps(value: number | null): string {
  if (value === null || !Number.isFinite(value)) return "—";
  return `${value.toFixed(1)} tok/s`;
}

/** `340 ms` below 1 s, `1.24 s` at/above 1 s, or an em dash. */
export function formatTtft(ms: number | null): string {
  if (ms === null || !Number.isFinite(ms)) return "—";
  if (ms < 1000) return `${Math.round(ms)} ms`;
  return `${(ms / 1000).toFixed(2)} s`;
}

/** `YYYY-MM-DD` in the local timezone. */
export function formatLocalDate(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

/**
 * Resolve a date-range preset into inclusive start/end dates.
 * `7d`/`30d`/`90d` are windows ending today; `all` is unbounded.
 */
export function computeDateRange(
  preset: DateRangePreset,
  customStart: string,
  customEnd: string,
): { startDate: string | null; endDate: string | null } {
  if (preset === "all") {
    return { startDate: null, endDate: null };
  }
  if (preset === "custom") {
    return { startDate: customStart || null, endDate: customEnd || null };
  }
  const days = preset === "7d" ? 7 : preset === "30d" ? 30 : 90;
  const endDate = new Date();
  const startDate = new Date();
  startDate.setDate(endDate.getDate() - (days - 1));
  return {
    startDate: formatLocalDate(startDate),
    endDate: formatLocalDate(endDate),
  };
}
