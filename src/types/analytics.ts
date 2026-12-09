// Mirrors src-tauri/src/models.rs and the settings model
// (#[serde(rename_all = "camelCase")]) 1:1.

export type DataSourceKind = "sqlite" | "legacyJson" | "none";

export interface DataSourceInfo {
  kind: DataSourceKind;
  path: string | null;
  resolvedFrom: string;
}

export interface DailyStats {
  date: string;
  uncachedInput: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
  reasoning: number;
  totalTokens: number;
  processedTokens: number;
  totalPromptTokens: number;
  cacheHitRate: number;
  requestCount: number;
  cost: number;
  avgTps: number | null;
  avgTtftMs: number | null;
  medianTtftMs: number | null;
  tpsSampleCount: number;
  ttftSampleCount: number;
}

export interface ModelStats {
  providerId: string;
  modelId: string;
  modelKey: string;
  uncachedInput: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
  reasoning: number;
  totalTokens: number;
  processedTokens: number;
  totalPromptTokens: number;
  cacheHitRate: number;
  requestCount: number;
  cost: number;
  sharePercent: number;
  avgTps: number | null;
  avgTtftMs: number | null;
  medianTtftMs: number | null;
  tpsSampleCount: number;
  ttftSampleCount: number;
}

export interface AnalyticsSummary {
  totalTokens: number;
  processedTokens: number;
  uncachedInput: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
  reasoning: number;
  totalPromptTokens: number;
  overallCacheHitRate: number;
  totalRequests: number;
  totalCost: number;
  topModel: string | null;
  avgTps: number | null;
  avgTtftMs: number | null;
  medianTtftMs: number | null;
  tpsSampleCount: number;
  ttftSampleCount: number;
}

export interface AnalyticsReport {
  source: DataSourceInfo;
  summary: AnalyticsSummary;
  daily: DailyStats[];
  models: ModelStats[];
  availableModels: string[];
  warnings: string[];
}

export interface AnalyticsFilter {
  startDate: string | null;
  endDate: string | null;
  modelKey: string | null;
}

export type Theme = "light" | "dark";

export interface AppSettings {
  customPath: string | null;
  language: string | null;
  proxyUrl: string | null;
  theme: Theme | null;
}

export type DateRangePreset = "7d" | "30d" | "90d" | "all" | "custom";
