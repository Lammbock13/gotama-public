import { useCallback, useEffect, useState } from "react";
import {
  CONNECTION_EVENT,
  getProfiles,
  PROFILE_EVENT,
  type ProfileSummary,
} from "./desktop";

/** Liest die Profilliste und folgt Wechseln und Verbindungsänderungen. */
export function useProfiles(): {
  profiles: ProfileSummary[];
  reload: () => void;
} {
  const [profiles, setProfiles] = useState<ProfileSummary[]>([]);

  const reload = useCallback(() => {
    void getProfiles().then((list) => {
      if (list) setProfiles(list);
    });
  }, []);

  useEffect(() => {
    reload();
    window.addEventListener(CONNECTION_EVENT, reload);
    window.addEventListener(PROFILE_EVENT, reload);
    return () => {
      window.removeEventListener(CONNECTION_EVENT, reload);
      window.removeEventListener(PROFILE_EVENT, reload);
    };
  }, [reload]);

  return { profiles, reload };
}
