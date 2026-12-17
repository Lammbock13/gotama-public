import type { ReactNode } from "react";

type Tone = "neutral" | "accent" | "ok" | "warn" | "danger";

export function StatusBadge({
  children,
  tone = "neutral",
  title,
}: {
  children: ReactNode;
  tone?: Tone;
  title?: string;
}) {
  const className = tone === "neutral" ? "badge" : `badge badge--${tone}`;

  return (
    <span className={className} title={title}>
      {children}
    </span>
  );
}
