import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";

/** Anzeigenamen für erteilte Google-Scopes, ohne doppelte Einträge. */
export function scopeLabel(scope: string, t: TFunction): string {
  const tail = scope.split("/").pop() ?? scope;
  switch (tail) {
    case "tasks":
      return t("scopes.tasks");
    case "gmail.modify":
      return t("scopes.gmailModify");
    case "gmail.send":
      return t("scopes.gmailSend");
    case "calendar.events":
      return t("scopes.calendarEvents");
    case "calendar.calendarlist.readonly":
      return t("scopes.calendarList");
    case "drive.file":
      return t("scopes.driveFile");
    case "drive.readonly":
      return t("scopes.driveReadonly");
    case "documents":
      return t("scopes.documents");
    case "email":
    case "openid":
      return t("scopes.account");
    default:
      return tail;
  }
}

export function ScopeTags({ scopes }: { scopes: string[] }) {
  const { t } = useTranslation();
  const labels = Array.from(new Set(scopes.map((scope) => scopeLabel(scope, t))));

  return (
    <ul className="scope-list">
      {labels.map((label) => (
        <li key={label} className="tag mono" title={label}>
          {label}
        </li>
      ))}
    </ul>
  );
}
