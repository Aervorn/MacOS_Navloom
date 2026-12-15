import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  changeBackupFolder,
  cleanBackups,
  moveBackups,
  openBackupFolder,
  readSettings,
  setPruning,
  type SettingsState,
} from "../../api";
import { readFontFamilies } from "../../api";
import { applyFont, applyLanguage, applyTheme, savedFont, savedLanguage, savedTheme, THEMES, type AppearanceChoice, type LanguageChoice, type ThemeChoice } from "../../preferences";
import type { Updater } from "../../useUpdater";
import { writeError } from "../../writeError";
import { showToast } from "../../toast";

interface Props {
  updater: Updater;
  version: string;
  appearance: AppearanceChoice;
  onAppearance: (choice: AppearanceChoice) => void;
  headerExtra: ReactNode;
}

/** De 1 à 100. Le brouillon permet d'effacer le champ avant de retaper un nombre. */
function NumberField({ value, onChange }: { value: number; onChange: (value: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input
      type="number"
      min={1}
      max={100}
      value={draft ?? value}
      onBlur={() => setDraft(null)}
      onChange={(e) => {
        setDraft(e.target.value);
        const next = Number(e.target.value);
        if (Number.isInteger(next) && next >= 1 && next <= 100) onChange(next);
      }}
    />
  );
}

export function SettingsView({ updater, version, appearance, onAppearance, headerExtra }: Props) {
  const { t } = useTranslation();
  const [language, setLanguage] = useState(savedLanguage);
  const [theme, setTheme] = useState<ThemeChoice>(savedTheme);
  const [font, setFont] = useState(savedFont);
  const [fonts, setFonts] = useState<string[]>([]);
  useEffect(() => {
    readFontFamilies().then(setFonts).catch(() => setFonts([]));
  }, []);
  const [state, setState] = useState<SettingsState | null>(null);
  /** Sauvegardes restées dans l'ancien dossier, en attente d'une décision. */
  const [left, setLeft] = useState(0);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (message) showToast(message);
  }, [message]);

  const run = (action: () => Promise<unknown>) => {
    setMessage(null);
    setError(null);
    action().catch((e) => setError(writeError(e, t)));
  };
  useEffect(() => run(async () => setState(await readSettings())), []);

  const changeFolder = (useDefault: boolean) =>
    run(async () => {
      const count = await changeBackupFolder(useDefault);
      setLeft(count);
      setState(await readSettings());
    });

  const pruning = (change: Partial<SettingsState["settings"]>) =>
    run(async () => setState(await setPruning({ ...state!.settings, ...change })));

  const choice = <V extends string>(value: V, values: readonly V[], change: (v: V) => void, label: string) => (
    <div className="segmented" role="group" aria-label={label}>
      {values.map((v) => (
        <button key={v} className={value === v ? "selected" : ""} aria-pressed={value === v} onClick={() => change(v)}>
          {t(`settings.${v as AppearanceChoice | LanguageChoice}`)}
        </button>
      ))}
    </div>
  );

  const keep = (key: "keepBeforeWrite" | "keepBeforeRestore") => (
    <label className="setting">
      <span>{t(`settings.${key}`)}</span>
      <NumberField value={state!.settings[key]} onChange={(value) => void pruning({ [key]: value })} />
    </label>
  );

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>{t("nav.settings")}</h1>
        <div className="spacer" data-tauri-drag-region />
        {headerExtra}
      </header>

      <div className="content settings">
        {error && <p className="banner notice">{error}</p>}

        <div className="settings-grid">
        <div>
        <h2 className="label">{t("settings.general")}</h2>
        <section className="card">
          <div className="setting">
            <span>{t("settings.appearance")}</span>
            {choice<AppearanceChoice>(appearance, ["system", "light", "dark"], onAppearance, t("settings.appearance"))}
          </div>
          <div className="setting">
            <span>{t("settings.language")}</span>
            {choice<LanguageChoice>(
              language,
              ["system", "fr", "en"],
              (v) => (applyLanguage(v), setLanguage(v), setMessage(null)),
              t("settings.language"),
            )}
          </div>
          <div className="setting">
            <span>{t("settings.theme")}</span>
            <select
              aria-label={t("settings.theme")}
              value={theme}
              onChange={(e) => {
                const next = e.target.value as ThemeChoice;
                setTheme(next);
                applyTheme(next);
              }}
            >
              {THEMES.map((id) => (
                <option key={id} value={id}>
                  {t(`settings.theme_${id}`)}
                </option>
              ))}
            </select>
          </div>
          <div className="setting">
            <span>{t("settings.uiFont")}</span>
            <select
              className="font-input"
              aria-label={t("settings.uiFont")}
              value={font}
              onChange={(e) => {
                setFont(e.target.value);
                applyFont(e.target.value);
              }}
            >
              <option value="">{t("settings.uiFontSystem")}</option>
              {(font && !fonts.includes(font) ? [font, ...fonts] : fonts).map((f) => (
                <option key={f} value={f}>
                  {f}
                </option>
              ))}
            </select>
          </div>
          <div className="setting font-sample">
            <span className="font-preview">{t("settings.uiFontSample")}</span>
          </div>
        </section>

        <h2 className="label">{t("settings.updates")}</h2>
        <section className="card">
          <div className="setting">
            <span className="row-text">
              <span>{t("settings.version", { version })}</span>
              {!updater.enabled && <span className="muted small">{t("update.disabled")}</span>}
            </span>
            <button className="button" disabled={!updater.enabled || updater.checking} onClick={() => updater.check(true)}>
              {t(updater.checking ? "update.checking" : "update.check")}
            </button>
          </div>
          <label className="setting">
            <span>{t("settings.autoUpdate")}</span>
            <input
              type="checkbox"
              checked={updater.auto}
              disabled={!updater.enabled}
              onChange={(e) => updater.setAuto(e.target.checked)}
            />
          </label>
        </section>

        </div>
        <div>
        <h2 className="label">{t("nav.backups")}</h2>
        {state && (
          <section className="card">
            <div className="setting">
              <span className="row-text">
                <span>{t("settings.folder")}</span>
                <span className="muted small path" title={state.folder}>
                  {state.folder}
                </span>
              </span>
              <button className="button" onClick={() => changeFolder(false)}>
                {t("settings.choose")}
              </button>
              <button className="button" disabled={!state.settings.backupDirectory} onClick={() => changeFolder(true)}>
                {t("settings.default")}
              </button>
              <button className="button" onClick={() => run(openBackupFolder)}>
                {t("settings.show")}
              </button>
            </div>
            {left > 0 && (
              <div className="setting">
                <span className="notice">{t("settings.left", { count: left })}</span>
                <button className="button" onClick={() => setLeft(0)}>
                  {t("settings.keepThere")}
                </button>
                <button
                  className="button primary"
                  onClick={() =>
                    run(async () => {
                      const count = await moveBackups();
                      setLeft(0);
                      setMessage(t("settings.moved", { count }));
                    })
                  }
                >
                  {t("settings.move")}
                </button>
              </div>
            )}
            <label className="setting">
              <span>{t("settings.autoPrune")}</span>
              <input type="checkbox" checked={state.settings.autoPrune} onChange={(e) => pruning({ autoPrune: e.target.checked })} />
            </label>
            {state.settings.autoPrune && (
              <>
                {keep("keepBeforeWrite")}
                {keep("keepBeforeRestore")}
                <div className="setting">
                  <span className="muted small">{t("settings.cleanHint")}</span>
                  <button
                    className="button"
                    onClick={() =>
                      run(async () => {
                        const count = await cleanBackups();
                        setMessage(count ? t("settings.cleaned", { count }) : t("settings.nothing"));
                      })
                    }
                  >
                    {t("settings.clean")}
                  </button>
                </div>
              </>
            )}
          </section>
        )}
        <p className="muted small settings-hint">{t("settings.hint")}</p>
        </div>
        </div>
      </div>
    </main>
  );
}
