import { BrowserSelect } from "../../BrowserSelect";
import { Trash2 } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { deleteBackup, listBackups, openBackupFolder, readSources, restoreBackup, revealBackup, type Backup, type ProfileRef } from "../../api";
import { useWriteStatus } from "../../useWriteStatus";
import { errorMessage } from "../../errorMessage";
import { Modal } from "../../Modal";
import { showToast } from "aervorn-ui";

/** Outil écrit dans le nom du fichier → vue de la barre latérale (les fichiers gardent les noms de la version Swift). */
const tools = { faviconsync: "nav.noIcon", twins: "nav.duplicates", ghosts: "nav.dead" } as const;

/** Les sauvegardes d'un profil, avec restauration. */
export function BackupsView({ headerExtra, onRestored }: { headerExtra: ReactNode; onRestored: () => void }) {
  const { t, i18n } = useTranslation();
  const [profiles, setProfiles] = useState<ProfileRef[]>([]);
  const [profileId, setProfileId] = useState("");
  const [backups, setBackups] = useState<Backup[] | null>(null);
  const [pending, setPending] = useState<Backup | null>(null);
  const [writing, setWriting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const status = useWriteStatus(pending ? profileId : null);

  useEffect(() => {
    readSources().then(
      (sources) => {
        setProfiles(sources.profiles);
        const last = localStorage.getItem("profile");
        setProfileId(sources.profiles.find((p) => p.id === last)?.id ?? sources.profiles[0]?.id ?? "");
      },
      (e) => setError(errorMessage(e, t)),
    );
  }, []);

  /** Augmente après chaque changement : la liste est relue. */
  const [round, setRound] = useState(0);
  const reload = () => setRound((n) => n + 1);
  useEffect(() => {
    if (!profileId) return;
    let stale = false;
    listBackups(profileId).then(
      (found) => !stale && setBackups(found),
      (e) => !stale && setError(errorMessage(e, t)),
    );
    return () => {
      stale = true;
    };
  }, [profileId, round, t]);

  const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "medium" });
  const blocked = status?.running
    ? "write.running"
    : pending?.category === "bookmarks" && status?.sync === "enabled"
      ? "write.sync"
      : null;
  const toolName = ({ tool }: Backup) => {
    if (!tool) return t("backups.old");
    if (tool === "echo") return "Echo";
    return t(tool in tools ? tools[tool as keyof typeof tools] : "backups.cleanup");
  };
  const content = (b: Backup) =>
    b.count === null ? t("backups.unreadable") : t(`backups.${b.category}`, { count: b.count });

  const restore = async () => {
    setWriting(true);
    setError(null);
    try {
      await restoreBackup(profileId, pending!.id);
      showToast(t("backups.restored"));
      onRestored();
      reload();
    } catch (e) {
      setError(errorMessage(e, t));
    } finally {
      setWriting(false);
      setPending(null);
    }
  };

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>{t("nav.backups")}</h1>
        <div className="spacer" data-tauri-drag-region />
        <button className="button" onClick={() => openBackupFolder().catch((e) => setError(errorMessage(e, t)))}>
          {t("backups.openFolder")}
        </button>
        <BrowserSelect
          value={profileId}
          label={t("library.profile")}
          options={profiles.map((p) => ({ id: p.id, browserId: p.browserId, label: `${p.browserName} — ${p.profileName}` }))}
          onChange={(id) => {
            setBackups(null);
            setError(null);
            setProfileId(id);
          }}
        />
        {headerExtra}
      </header>

      {error && <p className="banner notice">{error}</p>}

      <div className="backups">
        {backups?.length === 0 && <p className="empty">{t("backups.empty")}</p>}
        {backups?.map((b) => (
          <div className="backup" key={b.id}>
            <span className="row-text">
              <span>{date.format(b.date)}</span>
              <span className="muted small">
                {content(b)} · {Math.max(1, Math.round(b.size / 1024)).toLocaleString(i18n.language)} {t("backups.kb")}
              </span>
            </span>
            {b.beforeRestore && <span className="chip">{t("backups.beforeRestore")}</span>}
            <span className="chip">{toolName(b)}</span>
            <button className="button" onClick={() => revealBackup(profileId, b.id).catch((e) => setError(errorMessage(e, t)))}>
              {t("backups.reveal")}
            </button>
            <button className="button" disabled={b.count === null} onClick={() => (setError(null), setPending(b))}>
              {t("backups.restore")}
            </button>
            <button
              className="icon-button"
              title={t("backups.trash")}
              aria-label={t("backups.trash")}
              onClick={() => deleteBackup(profileId, b.id).then(reload, (e) => setError(errorMessage(e, t)))}
            >
              <Trash2 size={15} />
            </button>
          </div>
        ))}
      </div>

      {pending && (
        <Modal label={t("backups.confirmTitle")} locked={writing} onClose={() => setPending(null)}>
          <h3>{t("backups.confirmTitle")}</h3>
          <p>{t(`backups.confirm_${pending.category}`, { date: date.format(pending.date) })}</p>
          <p className="muted">{t("backups.confirmSafety")}</p>
          {blocked && <p className="notice">{t(blocked)}</p>}
          <div className="dialog-actions">
            <button className="button" autoFocus disabled={writing} onClick={() => setPending(null)}>
              {t("transfer.cancel")}
            </button>
            <button className="button danger" disabled={!status || !!blocked || writing} onClick={restore}>
              {t("backups.restore")}
            </button>
          </div>
        </Modal>
      )}
    </main>
  );
}
