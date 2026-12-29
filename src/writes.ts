// Une mise à jour ne relance jamais Navloom pendant une écriture : les commandes qui écrivent passent par `writing`.

let running = 0;
let blocked = false;

/** Lance une écriture, ou la refuse (code `relaunching`) si l'app est en train de se relancer. */
export async function writing<T>(write: () => Promise<T>): Promise<T> {
  if (blocked) throw new Error("relaunching");
  running++;
  try {
    return await write();
  } finally {
    running--;
  }
}

/** Juste avant la relance : `false` si une écriture est en cours, sinon plus aucune ne peut commencer. */
export function blockWrites(): boolean {
  if (running > 0) return false;
  blocked = true;
  return true;
}

/** La relance a échoué : Navloom reste ouvert, on peut de nouveau écrire. */
export function allowWrites() {
  blocked = false;
}
