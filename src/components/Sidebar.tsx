import { useTranslation } from "react-i18next";
import { hrefForView, NAV_ITEMS, type ViewId } from "../lib/navigation";
import { GoogleIcon, type GoogleService } from "./GoogleIcon";
import { NAV_ICONS } from "./Icons";

const GROUPS: { titleKey: string; items: ViewId[] }[] = [
  { titleKey: "sidebar.groups.start", items: ["search"] },
  { titleKey: "sidebar.groups.google", items: ["mail", "calendar", "tasks", "drive", "docs"] },
  { titleKey: "sidebar.groups.system", items: ["settings"] },
];

const GOOGLE_SERVICES: readonly GoogleService[] = [
  "mail",
  "calendar",
  "tasks",
  "drive",
  "docs",
];

function isGoogleService(id: ViewId): id is GoogleService {
  return (GOOGLE_SERVICES as readonly string[]).includes(id);
}

export function Sidebar({ active }: { active: ViewId }) {
  const { t } = useTranslation();

  return (
    <aside className="sidebar">
      <nav className="nav" aria-label={t("sidebar.navigation")}>
        {GROUPS.map((group) => (
          <div className="nav-group" key={group.titleKey}>
            <p className="nav-group__title">{t(group.titleKey)}</p>
            {group.items.map((id) => {
              const item = NAV_ITEMS.find((entry) => entry.id === id);
              if (!item) return null;

              const Icon = NAV_ICONS[id];
              const isActive = id === active;
              const label = t(`nav.${id}.label`);
              const description = t(`nav.${id}.description`);

              return (
                <a
                  key={id}
                  className="nav-item"
                  href={hrefForView(id)}
                  aria-current={isActive ? "page" : undefined}
                  aria-label={label}
                  title={description}
                >
                  <span
                    className={
                      isGoogleService(id)
                        ? "nav-item__icon nav-item__icon--google"
                        : "nav-item__icon"
                    }
                  >
                    {isGoogleService(id) ? (
                      <GoogleIcon service={id} size={20} />
                    ) : (
                      <Icon size={19} />
                    )}
                  </span>
                  <span className="nav-item__label">{label}</span>
                </a>
              );
            })}
          </div>
        ))}
      </nav>
      <p className="sidebar__note">{t("app.independentNote")}</p>
    </aside>
  );
}
