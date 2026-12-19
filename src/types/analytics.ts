// Mirrors src-tauri/src/models.rs and the settings model
// (#[serde(rename_all = "camelCase")]) 1:1.

export const agentNames = {
  opencode: "OpenCode",
  codex: "Codex",
  claude: "Claude Code",
  agy: "Antigravity",
  grok: "Grok",
} as const;
export type AgentId = keyof typeof agentNames;
export type AgentPaths = Partial<Record<AgentId, string>>;
export interface AgentSource {
  agentId: AgentId;
  status: "ready" | "empty" | "missing" | "partial" | "raw";
  errors: number;
  excluded: number;
}
export interface AgentStats {
  agentId: AgentId;
  totalTokens: number;
  requests: number;
  observations: number;
  cacheHitRate: number | null;
  avgTps: number | null;
  medianTtftMs: number | null;
  cacheSamples: number;
  costSamples: number;
  knownCost: number;
  tpsSamples: number;
  ttftSamples: number;
}
export interface RawUsage {
  date: string;
  modelId: string;
  input: number | null;
  output: number | null;
  cacheRead: number | null;
}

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
  unclassified: number;
  cacheDenominator: number;
  cacheNumerator: number;
  totalPromptTokens: number;
  cacheHitRate: number;
  observations: number;
  requestCount: number;
  cost: number | null;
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
  unclassified: number;
  cacheDenominator: number;
  cacheNumerator: number;
  totalPromptTokens: number;
  cacheHitRate: number;
  observations: number;
  requestCount: number;
  cost: number | null;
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
  unclassified: number;
  cacheDenominator: number;
  cacheNumerator: number;
  uncachedInput: number;
  cacheRead: number;
  cacheWrite: number;
  output: number;
  reasoning: number;
  totalPromptTokens: number;
  overallCacheHitRate: number;
  observations: number;
  totalRequests: number;
  totalCost: number | null;
  topModel: string | null;
  avgTps: number | null;
  avgTtftMs: number | null;
  medianTtftMs: number | null;
  tpsSampleCount: number;
  ttftSampleCount: number;
}

export interface AnalyticsReport {
  source: DataSourceInfo;
  sources: AgentSource[];
  agents: AgentStats[];
  rawUsage: RawUsage[];
  filter: AnalyticsFilter;
  summary: AnalyticsSummary;
  today: {
    date: string;
    summary: AnalyticsSummary;
    agents: Partial<Record<AgentId, AnalyticsSummary>>;
  };
  daily: DailyStats[];
  models: ModelStats[];
  availableModels: string[];
  warnings: string[];
}

export interface AnalyticsFilter {
  agentId: AgentId | null;
  startDate: string | null;
  endDate: string | null;
  modelKey: string | null;
}

export type Theme = "light" | "dark";

export interface AppSettings {
  customPath: string | null;
  agentPaths?: AgentPaths;
  language: string | null;
  proxyUrl: string | null;
  theme: Theme | null;
}

export type DateRangePreset = "7d" | "30d" | "90d" | "all" | "custom";
