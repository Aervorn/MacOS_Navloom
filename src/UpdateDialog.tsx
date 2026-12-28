import { UpdateNotes } from "aervorn-ui";
import { useTranslation } from "react-i18next";
import { Modal } from "./Modal";
import type { Updater } from "./useUpdater";

/** Mise à jour disponible, avec ses notes de version dans la langue de l'interface (même fenêtre que Glypho). */
export function UpdateDialog({ updater, current }: { updater: Updater; current: string }) {
  const { t, i18n } = useTranslation();
  if (!updater.dialogOpen || !updater.version) return null;
  return (
    <Modal label={t("update.title")} width={480} onClose={updater.close}>
      <h3>{t("update.title")}</h3>
      <p className="muted">{t("update.message", { version: updater.version, current: current || "?" })}</p>
      <UpdateNotes notes={updater.notes} lang={i18n.language} title={t("update.notes")} />
      <div className="dialog-actions">
        <button className="button" onClick={updater.close}>
          {t("update.later")}
        </button>
        <button className="button primary" autoFocus onClick={updater.install}>
          {t("update.install")}
        </button>
      </div>
    </Modal>
  );
}
