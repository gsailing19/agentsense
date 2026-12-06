import { createContext, useCallback, useContext, useEffect, useState, type ReactNode } from "react";
import { get_app_config, set_app_config } from "../lib/contract.generated";
import { isTauriRuntime } from "../lib/ipc";

export type ThemeChoice = "system" | "light" | "dark";

interface ThemeCtx {
  theme: ThemeChoice;
  setTheme: (next: ThemeChoice) => void;
}

const STORAGE_KEY = "agentsense-color-scheme";
const ThemeContext = createContext<ThemeCtx | null>(null);

function applyThemeToDom(choice: ThemeChoice) {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="color-scheme"]');
  if (choice === "light" || choice === "dark") {
    document.documentElement.dataset.theme = choice;
    if (meta) meta.content = choice;
    try {
      window.localStorage.setItem(STORAGE_KEY, choice);
    } catch {
      // Ignore storage failure
    }
  } else {
    delete document.documentElement.dataset.theme;
    if (meta) meta.content = "light dark";
    try {
      window.localStorage.removeItem(STORAGE_KEY);
    } catch {
      // Ignore storage failure
    }
  }
}

function readInitialTheme(): ThemeChoice {
  try {
    const q = new URLSearchParams(window.location.search).get("theme");
    if (q === "light" || q === "dark") return q;
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === "light" || stored === "dark") return stored;
  } catch {
    // Ignore storage failure
  }
  return "system";
}

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setThemeState] = useState<ThemeChoice>(readInitialTheme);

  useEffect(() => {
    applyThemeToDom(theme);
  }, [theme]);

  useEffect(() => {
    const q = new URLSearchParams(window.location.search).get("theme");
    if (q === "light" || q === "dark") return;
    if (!isTauriRuntime()) return;

    let active = true;
    get_app_config("theme")
      .then((stored) => {
        if (!active) return;
        const choice: ThemeChoice =
          stored === "light" || stored === "dark" ? stored : "system";
        setThemeState(choice);
        applyThemeToDom(choice);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    const onStorage = (ev: StorageEvent) => {
      if (ev.key !== STORAGE_KEY) return;
      const next: ThemeChoice =
        ev.newValue === "light" || ev.newValue === "dark" ? ev.newValue : "system";
      setThemeState(next);
      applyThemeToDom(next);
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  const setTheme = useCallback((next: ThemeChoice) => {
    setThemeState(next);
    applyThemeToDom(next);
    if (isTauriRuntime()) {
      set_app_config("theme", next).catch(() => {});
    }
  }, []);

  return (
    <ThemeContext.Provider value={{ theme, setTheme }}>
      {children}
    </ThemeContext.Provider>
  );
}

export function useTheme(): ThemeCtx {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be inside ThemeProvider");
  return ctx;
}
