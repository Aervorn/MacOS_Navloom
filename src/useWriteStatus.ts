import { useEffect, useState } from "react";
import { readWriteStatus, type WriteStatus } from "./api";

/** Tant qu'une confirmation est ouverte : le navigateur est-il fermé, la synchro inactive ? */
export function useWriteStatus(profileId: string | null) {
  const [status, setStatus] = useState<WriteStatus | null>(null);

  useEffect(() => {
    setStatus(null);
    if (!profileId) return;
    let stale = false;
    let timer: ReturnType<typeof setTimeout>;
    const read = () =>
      readWriteStatus(profileId)
        .then((s) => !stale && setStatus(s))
        .catch(() => {})
        .finally(() => !stale && (timer = setTimeout(read, 2000)));
    void read();
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [profileId]);

  return status;
}
