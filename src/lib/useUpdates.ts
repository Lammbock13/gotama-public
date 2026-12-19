import { useEffect, useState } from "react";
import {
  checkForUpdates,
  installUpdate,
  isDesktop,
  openUpdateDownload,
  type UpdateStatus,
} from "./desktop";

/**
 * Update-Prüfung und Update-Einspielung für die ganze App.
 *
 * Geprüft wird 15 Sekunden nach dem Start und danach alle 24 Stunden, jeweils
 * als anonymer GET in der nativen Schicht. Auf Windows wird das Update
 * automatisch im Hintergrund installiert, wenn der Kunde seit einer Minute
 * nichts getippt oder geklickt hat. macOS, Linux und Android zeigen nur den
 * Hinweis mit dem manuellen Weg.
 */

const CHECK_DELAY_MS = 15_000;
const CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;
const AUTO_IDLE_MS = 60_000;
const AUTO_TICK_MS = 10_000;

export type UpdatePhase = "idle" | "checking" | "installing" | "installed";

interface UpdateState {
  status: UpdateStatus | null;
  phase: UpdatePhase;
  checkFailed: boolean;
  installFailed: boolean;
  dismissedVersion: string | null;
}

let state: UpdateState = {
  status: null,
  phase: "idle",
  checkFailed: false,
  installFailed: false,
  dismissedVersion: null,
};

const listeners = new Set<() => void>();
let started = false;
let lastActivity = Date.now();
let autoAttemptedVersion: string | null = null;

function emit() {
  for (const listener of listeners) listener();
}

function setState(next: Partial<UpdateState>) {
  state = { ...state, ...next };
  emit();
}

export async function runUpdateCheck(): Promise<void> {
  if (!isDesktop() || state.phase === "checking" || state.phase === "installing") return;
  setState({ phase: "checking", checkFailed: false });
  const status = await checkForUpdates();
  if (!status) {
    // Fehler: still schlafen und beim nächsten Durchlauf neu versuchen.
    setState({ phase: "idle", checkFailed: true });
    return;
  }
  setState({ status, phase: "idle", checkFailed: false });
}

export async function installUpdateNow(auto = false): Promise<boolean> {
  if (!isDesktop() || state.phase === "installing") return false;
  const status = state.status;
  if (!status?.available) return false;

  if (status.action === "browser") {
    try {
      await openUpdateDownload();
      return true;
    } catch {
      setState({ installFailed: true });
      return false;
    }
  }
  if (status.action !== "auto") return false;

  if (auto) autoAttemptedVersion = status.version;
  setState({ phase: "installing", installFailed: false });
  try {
    await installUpdate();
    // Auf Windows beendet der Installer die App und startet sie neu. Kommt der
    // Aufruf zurück, bleibt die neue Version bis zum nächsten Start aktiv.
    setState({ phase: "installed" });
    return true;
  } catch {
    // Alte Version bleibt nutzbar; kein automatischer zweiter Versuch.
    setState({ phase: "idle", installFailed: true });
    return false;
  }
}

export function dismissUpdate(): void {
  if (state.status?.version) {
    setState({ dismissedVersion: state.status.version });
  }
}

export function startUpdateChecker(): void {
  if (started || !isDesktop()) return;
  started = true;

  const onActivity = () => {
    lastActivity = Date.now();
  };
  for (const event of ["keydown", "input", "compositionstart", "pointerdown", "mousedown", "touchstart"]) {
    window.addEventListener(event, onActivity, { passive: true });
  }

  window.setTimeout(() => {
    void runUpdateCheck();
    window.setInterval(() => void runUpdateCheck(), CHECK_INTERVAL_MS);
  }, CHECK_DELAY_MS);

  window.setInterval(() => {
    const current = state;
    if (
      current.status?.available &&
      current.status.action === "auto" &&
      current.phase === "idle" &&
      autoAttemptedVersion !== current.status.version &&
      Date.now() - lastActivity >= AUTO_IDLE_MS
    ) {
      void installUpdateNow(true);
    }
  }, AUTO_TICK_MS);
}

export function useUpdates() {
  const [, force] = useState(0);

  useEffect(() => {
    startUpdateChecker();
    const listener = () => force((value) => value + 1);
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  }, []);

  return {
    status: state.status,
    phase: state.phase,
    checkFailed: state.checkFailed,
    installFailed: state.installFailed,
    dismissedVersion: state.dismissedVersion,
    checkNow: runUpdateCheck,
    installNow: () => installUpdateNow(false),
    dismiss: dismissUpdate,
  };
}
