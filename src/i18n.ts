import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";
import fr from "./locales/fr.json";

// Anglais comme langue source, français si le système est en français.
export const systemLanguage = navigator.language.startsWith("fr") ? "fr" : "en";
// Le choix des Réglages passe avant.
const saved = localStorage.getItem("language");
const language = saved === "fr" || saved === "en" ? saved : systemLanguage;
document.documentElement.lang = language;

void i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, fr: { translation: fr } },
  lng: language,
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

export default i18n;
