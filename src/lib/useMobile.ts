import { useEffect, useState } from "react";

/**
 * Schmale, hochkantige Ansicht (Handy). Die Umschaltung hängt allein an der
 * Breite und gilt damit für Android und später iOS gleich. Die CSS-Regeln in
 * `src/styles/app.css` nutzen dieselbe Grenze.
 */
export const MOBILE_QUERY = "(max-width: 720px)";

export function isMobileLayout(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia(MOBILE_QUERY).matches
  );
}

export function useMobileLayout(): boolean {
  const [mobile, setMobile] = useState<boolean>(isMobileLayout);

  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const query = window.matchMedia(MOBILE_QUERY);
    const update = () => setMobile(query.matches);
    update();
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, []);

  return mobile;
}
