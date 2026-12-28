import { showToast } from "aervorn-ui";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { checkUpdate, installUpdate, updatesEnabled, type UpdateInfo } from "./api";
import { errorMessage } from "./errorMessage";

const DAY = 24 * 60 * 60 * 1000;

/** Même système que Glypho : la ligne de la barre latérale annonce la version, la fenêtre propose de
 * l'installer, et tout le reste (à jour, erreur, téléchargement) passe par un message bref. */
export interface Updater {
  enabled: boolean;
  checking: boolean;
  /** La dernière recherche réussie n'a rien trouvé : la ligne de la barre latérale le dit. */
  upToDate: boolean;
  installing: boolean;
  /** La version proposée. */
  version: string | null;
  /** Ses notes de version. */
  notes: string;
  dialogOpen: boolean;
  auto: boolean;
  setAuto: (auto: boolean) => void;
  /** `announce` : recherche demandée par le menu ou les Réglages, le résultat s'affiche ; sinon seule la ligne de la barre change. */
  check: (announce?: boolean) => void;
  open: () => void;
  close: () => void;
  install: () => void;
}

/** `current` : la version installée. */
export function useUpdater(current: string): Updater {
  const { t } = useTranslation();
  // Dès le départ dans l'app publiée : sinon la ligne afficherait « Version » le temps que Rust réponde.
  const [enabled, setEnabled] = useState(!import.meta.env.DEV);
  const [checking, setChecking] = useState(false);
  const [upToDate, setUpToDate] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [found, setFound] = useState<UpdateInfo | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [auto, setAutoState] = useState(() => localStorage.getItem("autoUpdate") !== "off");

  useEffect(() => {
    updatesEnabled().then(
      (value) => setEnabled(!!value),
      () => {},
    );
  }, []);

  const store = useCallback((update: UpdateInfo | null) => {
    setFound(update);
    setUpToDate(!update);
  }, []);

  // Au lancement puis une fois par jour, sans rien afficher d'autre que la ligne de la barre latérale.
  useEffect(() => {
    if (!enabled || !auto) return;
    const run = () => void checkUpdate().then(store, () => {}); // pas de réseau : on réessaiera
    run();
    const timer = setInterval(run, DAY);
    return () => clearInterval(timer);
  }, [enabled, auto, store]);

  const setAuto = (next: boolean) => {
    setAutoState(next);
    if (next) localStorage.removeItem("autoUpdate");
    else localStorage.setItem("autoUpdate", "off");
  };

  const check = useCallback(
    (announce = false) => {
      if (!enabled) {
        if (announce) showToast(t("update.disabled"));
        return;
      }
      if (checking || installing) return;
      setChecking(true);
      checkUpdate()
        .then(
          (update) => {
            store(update);
            if (!announce) return;
            if (update) setDialogOpen(true);
            else showToast(t("update.upToDate", { version: current }));
          },
          (e) => showToast(t("update.error", { message: errorMessage(e, t) })),
        )
        .finally(() => setChecking(false));
    },
    [enabled, checking, installing, store, current, t],
  );

  const install = () => {
    setDialogOpen(false);
    setInstalling(true);
    showToast(t("update.downloading"));
    // En cas de succès l'app redémarre.
    installUpdate().catch((e) => {
      setInstalling(false);
      showToast(t("update.installError", { message: errorMessage(e, t) }));
    });
  };

  return {
    enabled,
    checking,
    upToDate,
    installing,
    version: found?.version ?? null,
    notes: found?.notes ?? "",
    dialogOpen,
    auto,
    setAuto,
    check,
    open: () => setDialogOpen(true),
    close: useCallback(() => setDialogOpen(false), []),
    install,
  };
}
