import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import type { ViewId } from "../lib/navigation";
import { Dock } from "./Dock";
import { ResizeHandles } from "./ResizeHandles";
import { Sidebar } from "./Sidebar";
import { Titlebar } from "./Titlebar";

export function AppShell({
  active,
  children,
}: {
  active: ViewId;
  children: ReactNode;
}) {
  const { t } = useTranslation();

  return (
    <div className="app">
      <a className="skip-link" href="#main">
        {t("app.skipToContent")}
      </a>
      <Titlebar />
      <ResizeHandles />
      <div className="workspace">
        <Sidebar active={active} />
        <main className="main" id="main" tabIndex={-1}>
          <div className="page">{children}</div>
        </main>
      </div>
      <Dock active={active} />
    </div>
  );
}
