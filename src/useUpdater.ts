import { useCallback, useEffect, useState } from "react";
import { checkUpdate, installUpdate, updatesEnabled } from "./api";

const DAY = 24 * 60 * 60 * 1000;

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
  /** Le résultat à montrer : après une recherche demandée, ou pour installer. */
  dialog: "available" | "upToDate" | "error" | null;
  error: string | null;
  auto: boolean;
  setAuto: (auto: boolean) => void;
  /** `announce` : montrer le résultat dans une fenêtre (menu de macOS, Réglages) ; sinon seule la ligne de la barre change. */
  check: (announce?: boolean) => void;
  open: () => void;
  close: () => void;
  install: () => void;
}

export function useUpdater(): Updater {
  const [enabled, setEnabled] = useState(false);
  const [checking, setChecking] = useState(false);
  const [upToDate, setUpToDate] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [version, setVersion] = useState<string | null>(null);
  const [notes, setNotes] = useState("");
  const [dialog, setDialog] = useState<Updater["dialog"]>(null);
  const [error, setError] = useState<string | null>(null);
  const [auto, setAutoState] = useState(() => localStorage.getItem("autoUpdate") !== "off");

  useEffect(() => {
    updatesEnabled().then(
      (value) => setEnabled(!!value),
      () => {},
    );
  }, []);

  // Au lancement puis une fois par jour, sans rien afficher d'autre que la ligne de la barre latérale.
  useEffect(() => {
    if (!enabled || !auto) return;
    const run = () =>
      checkUpdate().then(
        (found) => {
          setVersion(found?.version ?? null);
          setNotes(found?.notes ?? "");
          setUpToDate(!found);
        },
        () => {}, // pas de réseau : on réessaiera
      );
    void run();
    const timer = setInterval(run, DAY);
    return () => clearInterval(timer);
  }, [enabled, auto]);

  const setAuto = (next: boolean) => {
    setAutoState(next);
    if (next) localStorage.removeItem("autoUpdate");
    else localStorage.setItem("autoUpdate", "off");
  };

  const check = useCallback((announce?: boolean) => {
    setChecking(true);
    checkUpdate()
      .then(
        (found) => {
          setVersion(found?.version ?? null);
          setNotes(found?.notes ?? "");
          setUpToDate(!found);
          if (found) setDialog("available");
          else if (announce) setDialog("upToDate");
        },
        (e) => {
          setError(String(e));
          setDialog("error");
        },
      )
      .finally(() => setChecking(false));
  }, []);

  const install = () => {
    setInstalling(true);
    // En cas de succès l'app redémarre.
    installUpdate().catch((e) => {
      setInstalling(false);
      setError(String(e));
      setDialog("error");
    });
  };

  return {
    enabled,
    checking,
    upToDate,
    installing,
    version,
    notes,
    dialog,
    error,
    auto,
    setAuto,
    check,
    open: () => setDialog("available"),
    close: () => setDialog(null),
    install,
  };
}
