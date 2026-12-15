import { useTranslation } from "react-i18next";
import type { Updater } from "./useUpdater";
import { UpdateNotes } from "./UpdateNotes";

export function UpdateDialog({ updater }: { updater: Updater }) {
  const { t, i18n } = useTranslation();
  const { dialog, version, notes, installing, error, close, install } = updater;
  if (!dialog) return null;
  return (
    <div className="backdrop" onKeyDown={(e) => e.key === "Escape" && !installing && close()}>
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="update-title">
        <h3 id="update-title">{t(`update.${dialog}`, { version })}</h3>
        {dialog === "available" && <p className="muted">{t("update.restart")}</p>}
        {dialog === "available" && <UpdateNotes notes={notes} lang={i18n.language} title={t("update.notes")} />}
        {dialog === "error" && <p className="notice">{error}</p>}
        <div className="dialog-actions">
          <button className="button" autoFocus disabled={installing} onClick={close}>
            {t(dialog === "available" ? "update.later" : "update.ok")}
          </button>
          {dialog === "available" && (
            <button className="button primary" disabled={installing} onClick={install}>
              {t(installing ? "update.installing" : "update.install")}
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
