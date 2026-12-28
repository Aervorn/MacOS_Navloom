import { Globe, LockKeyhole, Network, Power, RefreshCw, UserRoundX, type LucideIcon } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { supportedBrowsers } from "../../api";

function InfoCard({ icon: Icon, color, title, children }: { icon: LucideIcon; color: string; title: string; children: ReactNode }) {
  return (
    <section className="info-card">
      <span className="info-icon" style={{ "--tint": color } as React.CSSProperties}>
        <Icon size={16} />
      </span>
      <div>
        <h3>{title}</h3>
        <p className="muted">{children}</p>
      </div>
    </section>
  );
}

/** Ce que Navloom ne fait pas, ce qu'il demande, et pourquoi la synchro des favoris gêne. */
export function GuideView({ headerExtra, showSync }: { headerExtra: ReactNode; showSync: boolean }) {
  const { t, i18n } = useTranslation();
  const [names, setNames] = useState<string[]>([]);
  useEffect(() => {
    supportedBrowsers().then(setNames, () => {});
  }, []);
  // Ouvert depuis « Synchro des favoris active » : on arrive sur l'explication, pas en haut de la page.
  const sync = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (showSync) sync.current?.scrollIntoView();
  }, [showSync, names]);
  const list = new Intl.ListFormat(i18n.language, { style: "long", type: "conjunction" }).format(names);

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>{t("nav.guide")}</h1>
        <div className="spacer" data-tauri-drag-region />
        {headerExtra}
      </header>
      <div className="content guide">
        <h2 className="label">{t("guide.limits")}</h2>
        <div className="info-grid">
          <InfoCard icon={Globe} color="var(--settings-blue)" title={t("guide.browsersTitle")}>
            {t("guide.browsersText", { names: list })}
          </InfoCard>
          <InfoCard icon={UserRoundX} color="var(--danger)" title={t("guide.accountTitle")}>
            {t("guide.accountText")}
          </InfoCard>
          <InfoCard icon={LockKeyhole} color="var(--warning)" title={t("guide.diskTitle")}>
            {t("guide.diskText")}
          </InfoCard>
          <InfoCard icon={Power} color="var(--warning)" title={t("guide.closedTitle")}>
            {t("guide.closedText")}
          </InfoCard>
          <InfoCard icon={Network} color="var(--settings-green)" title={t("guide.networkTitle")}>
            {t("guide.networkText")}
          </InfoCard>
        </div>

        <h2 className="label" ref={sync}>
          {t("guide.syncSection")}
        </h2>
        <section className="sync-guide">
          <h3>
            <RefreshCw size={15} /> {t("guide.syncTitle")}
          </h3>
          <p className="muted">{t("guide.syncIntro")}</p>
          <h4>{t("guide.vivaldi")}</h4>
          <ol>
            {[1, 2, 3, 4].map((n) => (
              <li key={n}>{t(`guide.step${n}`)}</li>
            ))}
          </ol>
          <p className="muted small">{t("guide.syncNote")}</p>
        </section>
      </div>
    </main>
  );
}
