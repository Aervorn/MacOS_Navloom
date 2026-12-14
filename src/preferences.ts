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
