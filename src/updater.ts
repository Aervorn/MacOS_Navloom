import { getIdentifier, getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { createUpdater, pluginBackend } from "aervorn-ui";
import { markedCount } from "./features/library/basket";
import i18n from "./i18n";
import { allowWrites, blockWrites } from "./writes";

/** Mises à jour : logique, textes et interface viennent d'aervorn-ui, comme dans les autres apps. */
export const updater = createUpdater({
  name: "Navloom",
  backend: pluginBackend(check, () =>
    relaunch().catch((e) => {
      allowWrites();
      throw e;
    }),
  ),
  version: getVersion,
  identifier: getIdentifier,
  dev: import.meta.env.DEV,
  language: () => i18n.language,
  // Le message de cette erreur s'affiche tel quel ; l'app propose alors « Relancer Navloom ».
  beforeRelaunch: async () => {
    if (!blockWrites()) throw new Error(i18n.t("write.busy"));
    const count = markedCount();
    if (count > 0) {
      allowWrites();
      throw new Error(i18n.t("basket.beforeRelaunch", { count }));
    }
  },
  // Réglage de la 0.3.1 et avant : « off » s'il était coupé, sinon absent.
  previousAuto: () => (localStorage.getItem("autoUpdate") === "off" ? false : undefined),
});
