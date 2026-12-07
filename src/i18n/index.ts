import i18n from "i18next";
import LanguageDetector from "i18next-browser-languagedetector";
import { initReactI18next } from "react-i18next";

import en from "./locales/en.json";
import ja from "./locales/ja.json";
import ko from "./locales/ko.json";
import vi from "./locales/vi.json";
import zhCN from "./locales/zh-CN.json";

export const SUPPORTED_LANGUAGES = ["ko", "en", "ja", "zh-CN", "vi"] as const;
export type SupportedLanguage = (typeof SUPPORTED_LANGUAGES)[number];

export const LANGUAGE_LABELS: Record<SupportedLanguage, string> = {
  ko: "한국어",
  en: "English",
  ja: "日本語",
  "zh-CN": "简体中文",
  vi: "Tiếng Việt",
};

export function normalizeLanguage(raw?: string | null): SupportedLanguage {
  const value = (raw ?? "").trim().toLowerCase().replace(/_/g, "-");
  if (!value) return "en";
  const primary = value.split("-")[0];
  switch (primary) {
    case "ko":
      return "ko";
    case "ja":
      return "ja";
    case "zh":
      return "zh-CN";
    case "vi":
      return "vi";
    default:
      return "en";
  }
}

i18n
  .use(LanguageDetector)
  .use(initReactI18next)
  .init({
    resources: {
      ko: { translation: ko },
      en: { translation: en },
      ja: { translation: ja },
      "zh-CN": { translation: zhCN },
      vi: { translation: vi },
    },
    fallbackLng: "en",
    supportedLngs: [...SUPPORTED_LANGUAGES],
    detection: {
      // Persistence is owned by the Tauri settings file; no localStorage/cookie cache.
      order: ["navigator"],
      caches: [],
      convertDetectedLanguage: (lng) => normalizeLanguage(lng),
    },
    interpolation: {
      escapeValue: false,
    },
  });

export default i18n;
