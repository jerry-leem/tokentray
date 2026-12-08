export interface LocalizedText {
  ko: string;
  en: string;
}

export type ChangeType = "added" | "changed" | "fixed" | "removed" | string;

export interface ChangelogEntry {
  type: ChangeType;
  ko: string;
  en: string;
}

export interface ChangelogRelease {
  version: string;
  date: string;
  summary: LocalizedText;
  changes: ChangelogEntry[];
}

export interface ChangelogResponse {
  releases: ChangelogRelease[];
  source: "remote" | "bundled";
  error: string | null;
}