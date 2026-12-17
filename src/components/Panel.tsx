import type { ReactNode } from "react";

export function Panel({
  title,
  hint,
  actions,
  children,
  className,
  flush = false,
}: {
  title?: string;
  hint?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
  flush?: boolean;
}) {
  const classes = ["panel"];
  if (flush) classes.push("panel--flush");
  if (className) classes.push(className);

  return (
    <section className={classes.join(" ")}>
      {title || actions ? (
        <header className="panel__head">
          <div className="panel__titles">
            {title ? <h2 className="panel__title">{title}</h2> : null}
            {hint ? <span className="panel__hint">{hint}</span> : null}
          </div>
          {actions ? <div className="panel__actions">{actions}</div> : null}
        </header>
      ) : null}
      <div className="panel__body">{children}</div>
    </section>
  );
}
