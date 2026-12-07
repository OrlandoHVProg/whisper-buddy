import { invoke, isTauri } from "@tauri-apps/api/core";
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useMemo, useState, type ReactNode } from "react";

type UiLanguage = "es" | "en";
export type UiLanguagePreference = "system" | UiLanguage;
export type Translate = (spanish: string, english: string) => string;

const storageKey = "whisperbuddy.ui-language";
const translations: Record<UiLanguage, Translate> = {
  es: (spanish) => spanish,
  en: (_spanish, english) => english,
};

function systemLanguage(): UiLanguage {
  for (const locale of navigator.languages?.length ? navigator.languages : [navigator.language]) {
    const language = locale.toLowerCase().split(/[-_]/, 1)[0];
    if (language === "es" || language === "en") return language;
  }
  return "en";
}

function loadPreference(): UiLanguagePreference {
  try {
    const saved = localStorage.getItem(storageKey);
    if (saved === "es" || saved === "en") return saved;
  } catch {
    // The preference still works for the current run if this webview disallows storage.
  }
  return "system";
}

interface I18n {
  language: UiLanguage;
  locale: "es-ES" | "en-US";
  preference: UiLanguagePreference;
  setPreference: (preference: UiLanguagePreference) => void;
  t: Translate;
}

const I18nContext = createContext<I18n | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [preference, setCurrentPreference] = useState(loadPreference);
  const [preferredSystemLanguage, setSystemLanguage] = useState(systemLanguage);
  const language = preference === "system" ? preferredSystemLanguage : preference;
  const setPreference = useCallback((next: UiLanguagePreference) => {
    setCurrentPreference(next);
    try {
      localStorage.setItem(storageKey, next);
    } catch {
      // Leaving a stored preference untouched preserves behavior for other windows.
    }
  }, []);

  useEffect(() => {
    function updateSystemLanguage() { setSystemLanguage(systemLanguage()); }
    window.addEventListener("languagechange", updateSystemLanguage);
    return () => window.removeEventListener("languagechange", updateSystemLanguage);
  }, []);

  useLayoutEffect(() => {
    document.documentElement.lang = language;
    if (isTauri()) {
      void invoke("wb_set_ui_locale", { locale: language }).catch(() => {
        // A web preview may simulate the bridge without handling the locale command.
      });
    }
  }, [language]);

  const value = useMemo<I18n>(() => ({
    language,
    locale: language === "es" ? "es-ES" : "en-US",
    preference,
    setPreference,
    t: translations[language],
  }), [language, preference, setPreference]);
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18n {
  const value = useContext(I18nContext);
  if (!value) throw new Error("Missing WhisperBuddy language provider");
  return value;
}
