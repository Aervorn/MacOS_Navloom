import { useCallback, useEffect, useState } from "react";
import { checkUpdate, installUpdate, updatesEnabled } from "./api";

const DAY = 24 * 60 * 60 * 1000;

export interface Updater {
  enabled: boolean;
  checking: boolean;
  installing: boolean;
  /** La version proposée. */
  version: string | null;
  /** Le résultat à montrer : après une recherche demandée, ou pour installer. */
  dialog: "available" | "upToDate" | "error" | null;
  error: string | null;
  auto: boolean;
  setAuto: (auto: boolean) => void;
  check: () => void;
  open: () => void;
  close: () => void;
  install: () => void;
}

export function useUpdater(): Updater {
  const [enabled, setEnabled] = useState(false);
  const [checking, setChecking] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [version, setVersion] = useState<string | null>(null);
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
        (found) => setVersion(found),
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

  const check = useCallback(() => {
    setChecking(true);
    checkUpdate()
      .then(
        (found) => {
          setVersion(found);
          setDialog(found ? "available" : "upToDate");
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
    installing,
    version,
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
