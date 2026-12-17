/** Initialen für den Avatar aus der Kontoadresse, ohne Kontodaten zu speichern. */
export function profileInitials(email: string | null | undefined): string {
  if (!email) return "G";
  const local = email.split("@")[0] ?? "";
  const letters = local.replace(/[^a-zA-Z0-9]/g, "");
  if (letters.length === 0) return "G";
  return letters.slice(0, 2).toUpperCase();
}

/** Feste, ruhige Farbstufe je Profil, damit Avatare unterscheidbar bleiben. */
export function profileTone(seed: string | null | undefined): number {
  const value = seed ?? "";
  let sum = 0;
  for (let index = 0; index < value.length; index += 1) {
    sum = (sum + value.charCodeAt(index)) % 4;
  }
  return sum;
}
