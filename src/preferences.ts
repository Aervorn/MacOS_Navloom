/** L'apparence et la langue : propres à l'interface, gardées par la WebView. */
import { getCurrentWindow } from "@tauri-apps/api/window";
import i18n, { systemLanguage } from "./i18n";

export type AppearanceChoice = "system" | "light" | "dark";
export type LanguageChoice = "system" | "fr" | "en";

export const savedAppearance = (): AppearanceChoice => {
  const saved = localStorage.getItem("appearance");
  return saved === "light" || saved === "dark" ? saved : "system";
};

/** Sans choix, on suit macOS. */
export function applyAppearance(choice: AppearanceChoice) {
  if (choice === "system") {
    localStorage.removeItem("appearance");
    delete document.documentElement.dataset.appearance;
  } else {
    localStorage.setItem("appearance", choice);
    document.documentElement.dataset.appearance = choice;
  }
  getCurrentWindow()
    .setTheme(choice === "system" ? null : choice)
    .catch(() => {});
}

export const savedLanguage = (): LanguageChoice => {
  const saved = localStorage.getItem("language");
  return saved === "fr" || saved === "en" ? saved : "system";
};

export function applyLanguage(choice: LanguageChoice) {
  if (choice === "system") localStorage.removeItem("language");
  else localStorage.setItem("language", choice);
  const language = choice === "system" ? systemLanguage : choice;
  document.documentElement.lang = language;
  void i18n.changeLanguage(language);
}

/** Thèmes de couleur, les mêmes que Nuvora, Flux et Glypho. */
export type ThemeChoice = "system" | "aurora" | "ocean" | "forest" | "sunset" | "rose" | "graphite";

/** Teinte de chaque thème ; `null` : la couleur d'accentuation de macOS. */
export const THEME_ACCENTS: Record<ThemeChoice, string | null> = {
  system: null,
  aurora: "rgb(107 77 245)",
  ocean: "rgb(18 153 199)",
  forest: "rgb(51 158 107)",
  sunset: "rgb(237 120 46)",
  rose: "rgb(230 84 140)",
  graphite: "rgb(115 122 138)",
};

export const THEMES = Object.keys(THEME_ACCENTS) as ThemeChoice[];

export const savedTheme = (): ThemeChoice => {
  const saved = localStorage.getItem("theme") as ThemeChoice | null;
  return saved && saved in THEME_ACCENTS ? saved : "system";
};

export function applyTheme(choice: ThemeChoice) {
  if (choice === "system") localStorage.removeItem("theme");
  else localStorage.setItem("theme", choice);
  const accent = THEME_ACCENTS[choice];
  if (accent) document.documentElement.style.setProperty("--accent", accent);
  else document.documentElement.style.removeProperty("--accent");
}

/** Police de l'interface : le nom d'une famille installée ; vide, celle de macOS. */
export const savedFont = () => localStorage.getItem("uiFont") ?? "";

export function applyFont(family: string) {
  const clean = family.replace(/["\\]/g, "").trim();
  if (clean) localStorage.setItem("uiFont", clean);
  else localStorage.removeItem("uiFont");
  document.documentElement.style.setProperty("--font-ui", clean ? `"${clean}", var(--font-system)` : "var(--font-system)");
}
