import { useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Archive, Copy, ImageOff, Library, Link2Off, Moon, Radio, Settings, Ship, Sun, Wrench } from "lucide-react";
import { FerryView } from "./features/ferry/FerryView";

type Appearance = "light" | "dark";

function initialAppearance(): Appearance {
  const saved = localStorage.getItem("appearance");
  const value =
    saved === "light" || saved === "dark"
      ? saved
      : window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light";
  if (saved) document.documentElement.dataset.appearance = value;
  return value;
}

/** Entrées pas encore portées : visibles pour montrer l'organisation, mais inactives. */
function Soon({ icon: Icon, label }: { icon: typeof Library; label: string }) {
  const { t } = useTranslation();
  return (
    <div className="nav disabled" aria-disabled="true">
      <Icon size={15} />
      {label}
      <span className="count">{t("nav.soon")}</span>
    </div>
  );
}

export default function App() {
  const { t } = useTranslation();
  const [tabCount, setTabCount] = useState<number | null>(null);
  const [appearance, setAppearance] = useState(initialAppearance);

  const toggleAppearance = () => {
    const next = appearance === "dark" ? "light" : "dark";
    setAppearance(next);
    document.documentElement.dataset.appearance = next;
    localStorage.setItem("appearance", next);
    void getCurrentWindow().setTheme(next);
  };

  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="label">{t("nav.bookmarks")}</div>
        <Soon icon={Library} label={t("nav.all")} />
        <Soon icon={Wrench} label={t("nav.fix")} />
        <Soon icon={ImageOff} label={t("nav.noIcon")} />
        <Soon icon={Copy} label={t("nav.duplicates")} />
        <Soon icon={Link2Off} label={t("nav.dead")} />
        <div className="label">{t("nav.between")}</div>
        <Soon icon={Radio} label="Echo" />
        <div className="nav selected" aria-current="page">
          <Ship size={15} color="#818cf8" />
          Ferry
          {!!tabCount && <span className="count">{tabCount}</span>}
        </div>
        <div className="spacer" />
        <Soon icon={Archive} label={t("nav.backups")} />
        <Soon icon={Settings} label={t("nav.settings")} />
        <div className="app-card">
          <span className="monogram">Nv</span>
          <div>
            <strong>Navloom</strong>
            <div className="muted small">{t("nav.preview")}</div>
          </div>
        </div>
      </nav>

      <FerryView
        onCount={setTabCount}
        headerExtra={
          <button className="icon-button" onClick={toggleAppearance} aria-label={t("theme")} title={t("theme")}>
            {appearance === "dark" ? <Sun size={16} /> : <Moon size={16} />}
          </button>
        }
      />
    </div>
  );
}
