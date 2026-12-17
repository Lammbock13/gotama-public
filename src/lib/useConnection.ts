import { useEffect, useState } from "react";
import {
  CONNECTION_EVENT,
  getConnectionStatus,
  type ConnectionStatus,
} from "./desktop";

/**
 * Liest den Verbindungsstatus und folgt dem Ereignis aus den Einstellungen.
 * `ready` unterscheidet „noch nicht geladen“ von „nicht verbunden“.
 */
export function useConnection(): {
  status: ConnectionStatus | null;
  ready: boolean;
} {
  const [status, setStatus] = useState<ConnectionStatus | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let current = true;

    const load = () => {
      void getConnectionStatus().then((next) => {
        if (!current) return;
        setStatus(next);
        setReady(true);
      });
    };

    load();
    window.addEventListener(CONNECTION_EVENT, load);

    return () => {
      current = false;
      window.removeEventListener(CONNECTION_EVENT, load);
    };
  }, []);

  return { status, ready };
}
