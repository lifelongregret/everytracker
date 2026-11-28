export type Theme = "dark" | "light" | "system";

const STORAGE_KEY = "everytracker.theme";

/**
 * Storage can be unavailable (private mode, a locked-down webview, tests), and a
 * theme preference is never worth an exception.
 */
function storage(): Storage | null {
  try {
    return window.localStorage ?? null;
  } catch {
    return null;
  }
}

export function loadTheme(): Theme {
  const stored = storage()?.getItem(STORAGE_KEY);
  if (stored === "dark" || stored === "light" || stored === "system") return stored;
  return "dark";
}

/** Resolves `system` against the OS preference. */
export function resolvedTheme(theme: Theme): "dark" | "light" {
  if (theme !== "system") return theme;
  if (typeof window.matchMedia !== "function") return "dark";
  return window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

/**
 * The whole theme is one attribute: `index.css` re-points the colour tokens for
 * `[data-theme="light"]`, so no component needs a second set of classes.
 */
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = resolvedTheme(theme);
}

export function saveTheme(theme: Theme): void {
  storage()?.setItem(STORAGE_KEY, theme);
  applyTheme(theme);
}

/** Follow the OS while the user has chosen `system`. */
export function watchSystemTheme(onChange: () => void): () => void {
  if (typeof window.matchMedia !== "function") return () => undefined;
  const query = window.matchMedia("(prefers-color-scheme: light)");
  const listener = () => onChange();
  query.addEventListener("change", listener);
  return () => query.removeEventListener("change", listener);
}
