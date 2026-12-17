import { useTranslation } from "react-i18next";
import { hrefForView, type ViewId } from "../lib/navigation";
import { GoogleIcon, type GoogleService } from "./GoogleIcon";
import { GridIcon } from "./Icons";

type DockId = "search" | GoogleService;

const DOCK_ITEMS: readonly DockId[] = [
  "search",
  "mail",
  "calendar",
  "tasks",
  "drive",
  "docs",
];

function isGoogleService(id: DockId): id is GoogleService {
  return id !== "search";
}

/**
 * Kleine Dockbar am unteren Rand der mobilen Ansicht. Sie zeigt nur Symbole;
 * die Namen stehen in `aria-label` und `title` für Bedienung und Vorlesen.
 * Einstellungen bleiben außerhalb der Dockbar über die Titelleiste erreichbar.
 */
export function Dock({ active }: { active: ViewId }) {
  const { t } = useTranslation();

  return (
    <nav className="dock" aria-label={t("sidebar.navigation")}>
      {DOCK_ITEMS.map((id) => {
        const label = t(`nav.${id}.label`);
        const description = t(`nav.${id}.description`);
        const isActive = id === active;

        return (
          <a
            key={id}
            className="dock__item"
            href={hrefForView(id)}
            aria-current={isActive ? "page" : undefined}
            aria-label={label}
            title={description}
          >
            <span className="dock__icon">
              {isGoogleService(id) ? (
                <GoogleIcon service={id} size={22} />
              ) : (
                <GridIcon size={22} />
              )}
            </span>
            <span className="dock__mark" aria-hidden="true" />
          </a>
        );
      })}
    </nav>
  );
}
