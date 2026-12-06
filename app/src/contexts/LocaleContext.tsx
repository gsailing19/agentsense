import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { get_app_config, set_app_config, sync_native_menu } from "../lib/contract.generated";
import { isTauriRuntime } from "../lib/ipc";

export type LocaleChoice = "system" | "en" | "zh";
export type ResolvedLocale = "en" | "zh";

interface LocaleCtx {
  choice: LocaleChoice;
  locale: ResolvedLocale;
  isZh: boolean;
  ready: boolean;
  setLocale: (next: LocaleChoice) => void;
}

const STORAGE_KEY = "agentsense-locale";
const LocaleContext = createContext<LocaleCtx | null>(null);

export function detectSystemLocale(): ResolvedLocale {
  try {
    const langs =
      navigator.languages && navigator.languages.length > 0
        ? navigator.languages
        : [navigator.language || "en"];
    const first = (langs[0] || "en").toLowerCase();
    return first.startsWith("zh") ? "zh" : "en";
  } catch {
    return "en";
  }
}

export function resolveLocaleChoice(choice: LocaleChoice): ResolvedLocale {
  if (choice === "en" || choice === "zh") return choice;
  return detectSystemLocale();
}

function readUrlLangOverride(): ResolvedLocale | null {
  try {
    const q = new URLSearchParams(window.location.search).get("lang")?.toLowerCase();
    if (q === "en" || q === "zh") return q;
  } catch {
    // Ignore URL errors
  }
  return null;
}

function readInitialChoice(): LocaleChoice {
  const urlOverride = readUrlLangOverride();
  if (urlOverride) return urlOverride;
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === "en" || stored === "zh") return stored;
  } catch {
    // Ignore storage errors
  }
  return "system";
}

function applyLocaleToDom(choice: LocaleChoice, resolved: ResolvedLocale) {
  document.documentElement.lang = resolved === "zh" ? "zh-CN" : "en";
  try {
    if (choice === "en" || choice === "zh") {
      window.localStorage.setItem(STORAGE_KEY, choice);
    } else {
      window.localStorage.removeItem(STORAGE_KEY);
    }
  } catch {
    // Ignore storage errors
  }
}

export function LocaleProvider({ children }: { children: ReactNode }) {
  const [choice, setChoiceState] = useState<LocaleChoice>(readInitialChoice);
  const [ready, setReady] = useState<boolean>(
    () => !isTauriRuntime() || readUrlLangOverride() !== null,
  );

  const locale = useMemo(() => resolveLocaleChoice(choice), [choice]);

  useEffect(() => {
    applyLocaleToDom(choice, locale);
  }, [choice, locale]);

  useEffect(() => {
    const urlOverride = readUrlLangOverride();
    if (urlOverride) {
      if (isTauriRuntime()) {
        sync_native_menu(urlOverride).catch(() => {});
      }
      setReady(true);
      return;
    }
    if (!isTauriRuntime()) {
      setReady(true);
      return;
    }

    let active = true;
    get_app_config("locale")
      .then((stored) => {
        if (!active) return;
        const next: LocaleChoice =
          stored === "en" || stored === "zh" ? stored : "system";
        const resolved = resolveLocaleChoice(next);
        setChoiceState(next);
        applyLocaleToDom(next, resolved);
        sync_native_menu(resolved).catch(() => {});
        setReady(true);
      })
      .catch(() => {
        if (active) setReady(true);
      });

    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    const onStorage = (ev: StorageEvent) => {
      if (ev.key !== STORAGE_KEY) return;
      const next: LocaleChoice =
        ev.newValue === "en" || ev.newValue === "zh" ? ev.newValue : "system";
      setChoiceState(next);
      applyLocaleToDom(next, resolveLocaleChoice(next));
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  const setLocale = useCallback((next: LocaleChoice) => {
    const resolved = resolveLocaleChoice(next);
    setChoiceState(next);
    applyLocaleToDom(next, resolved);
    if (isTauriRuntime()) {
      set_app_config("locale", next).catch(() => {});
      sync_native_menu(resolved).catch(() => {});
    }
  }, []);

  return (
    <LocaleContext.Provider
      value={{
        choice,
        locale,
        isZh: locale === "zh",
        ready,
        setLocale,
      }}
    >
      {children}
    </LocaleContext.Provider>
  );
}

export function useLocale(): LocaleCtx {
  const ctx = useContext(LocaleContext);
  if (!ctx) throw new Error("useLocale must be inside LocaleProvider");
  return ctx;
}
