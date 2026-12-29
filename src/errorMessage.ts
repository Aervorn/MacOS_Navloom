import { errorText } from "aervorn-ui";
import type { TFunction } from "i18next";

/** Codes du moteur : les refus d'écriture (`write.*`)… */
const refusals = ["running", "sync", "empty", "format", "lastCopy", "changed", "verification", "missingBackup", "unreadable", "noLocal", "sameProfile", "nothing", "sourceEmpty", "trash", "relaunching"];
/** … et les erreurs (`errors.*`), parfois suivies du message technique : « io: No such file ». */
const errors = ["io", "backup", "unknownProfile", "unknownBrowser", "badAddress", "openFailed", "offline", "connectionLost"];

/** Texte d'une erreur dans la langue de l'interface. Un code inconnu garde son message technique. */
export function errorMessage(error: unknown, t: TFunction): string {
  const message = errorText(error);
  const [, code = "", detail = ""] = /^(\w+)(?:: ([\s\S]*))?$/.exec(message) ?? [];
  if (refusals.includes(code)) return t(`write.${code}`);
  if (errors.includes(code)) return t(`errors.${code}`, { detail });
  return t("errors.unknown", { detail: message });
}
