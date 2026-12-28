import { Code2, LaptopMinimalCheck } from "lucide-react";
import { useTranslation } from "react-i18next";
import { openRepository } from "./api";
import { Modal } from "./Modal";
import icon from "../src-tauri/icons/128x128@2x.png";

/** Fenêtre « À propos de Navloom », ouverte par le menu de l'app (même style que Flux et Nuvora). */
export function AboutDialog({ version, onClose }: { version: string; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Modal className="about-dialog" label={t("about.title")} onClose={onClose}>
      <img className="about-icon" src={icon} alt="" draggable={false} />
      <h2>Navloom</h2>
      <p className="about-version">{t("settings.version", { version })}</p>
      <p className="about-pitch">{t("about.pitch")}</p>
      <div className="about-local">
        <strong>
          <LaptopMinimalCheck size={14} /> {t("about.localTitle")}
        </strong>
        <span>{t("about.localText")}</span>
      </div>
      <div className="about-credits">
        <span>{t("about.credits")}</span>
        <span>{t("about.stack")}</span>
      </div>
      <button className="about-link" onClick={() => void openRepository().catch(() => undefined)}>
        <Code2 size={13} /> {t("about.source")}
      </button>
    </Modal>
  );
}
