import type { SVGProps } from "react";
import type { ViewId } from "../lib/navigation";

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

/**
 * Einheitliches Icon-Set: 24er-Raster, 1,6 px Strich, runde Enden.
 * Alle Icons sind selbst gezeichnet. Keine Fremdassets.
 */
function Base({ size = 18, children, ...rest }: IconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  );
}

export function CalendarIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="3" y="5" width="18" height="16" rx="2.5" />
      <path d="M3 10h18M8 3v4M16 3v4" />
    </Base>
  );
}

export function MailIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="3" y="5" width="18" height="14" rx="2.5" />
      <path d="m4 7 8 6 8-6" />
    </Base>
  );
}

export function TasksIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <path d="m7.5 9.5 1.6 1.6 3-3M7.5 15.5l1.6 1.6 3-3M14.5 10h3M14.5 16h3" />
    </Base>
  );
}

export function DriveIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M9 3.5h6l6 10.5h-6z" />
      <path d="M9 3.5 3 14l3 5h6l-6-10.5" />
      <path d="M6 19h12l3-5" />
    </Base>
  );
}

export function SettingsIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M4 7h10M18 7h2M4 17h4M12 17h8" />
      <circle cx="16" cy="7" r="2.2" />
      <circle cx="10" cy="17" r="2.2" />
    </Base>
  );
}

export function ShieldIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M12 3 5 6v5c0 4.4 3 8.1 7 9.5 4-1.4 7-5.1 7-9.5V6z" />
      <path d="m9 11.5 2 2 4-4" />
    </Base>
  );
}

export function SearchIcon(props: IconProps) {
  return (
    <Base {...props}>
      <circle cx="11" cy="11" r="6.5" />
      <path d="m16 16 4.5 4.5" />
    </Base>
  );
}

export function PlusIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M12 5v14M5 12h14" />
    </Base>
  );
}

export function CheckIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="m5 12.5 4.5 4.5L19 7.5" />
    </Base>
  );
}

export function CloseIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="m6 6 12 12M18 6 6 18" />
    </Base>
  );
}

export function ChevronLeftIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="m14.5 6-6 6 6 6" />
    </Base>
  );
}

export function MoreIcon(props: IconProps) {
  return (
    <Base {...props}>
      <circle cx="12" cy="6" r="1" fill="currentColor" stroke="none" />
      <circle cx="12" cy="12" r="1" fill="currentColor" stroke="none" />
      <circle cx="12" cy="18" r="1" fill="currentColor" stroke="none" />
    </Base>
  );
}

export function ChevronRightIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="m9.5 6 6 6-6 6" />
    </Base>
  );
}

export function ArrowRightIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M4 12h15M13 6l6 6-6 6" />
    </Base>
  );
}

export function RefreshIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M20 12a8 8 0 1 1-2.34-5.66" />
      <path d="M20 4v5h-5" />
    </Base>
  );
}

export function PencilIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M4 20h4L19 9a2.1 2.1 0 0 0-3-3L5 17z" />
      <path d="m14 6 3 3" />
    </Base>
  );
}

export function TrashIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M4 7h16M9 7V4.5h6V7M6.5 7l.9 13h9.2l.9-13" />
      <path d="M10 11v5M14 11v5" />
    </Base>
  );
}

export function MinimizeIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M6 12h12" />
    </Base>
  );
}

export function MaximizeIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="6" y="6" width="12" height="12" rx="1.5" />
    </Base>
  );
}

export function RestoreIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="8" y="8" width="10" height="10" rx="1.4" />
      <path d="M6 16V7.4A1.4 1.4 0 0 1 7.4 6H16" />
    </Base>
  );
}

export function FolderIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v7A2.5 2.5 0 0 1 18.5 19h-13A2.5 2.5 0 0 1 3 16.5z" />
    </Base>
  );
}

export function DocsIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M6 3.5h8l4 4v13H6z" />
      <path d="M14 3.5v4h4M9 12h6M9 15.5h4" />
    </Base>
  );
}

export function LockIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="5" y="10.5" width="14" height="9.5" rx="2" />
      <path d="M8 10.5V8a4 4 0 0 1 8 0v2.5" />
    </Base>
  );
}

export function InboxIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M4 5.5h16v13H4z" />
      <path d="M4 13.5h4.5l1.8 2.5h3.4l1.8-2.5H20" />
    </Base>
  );
}

export function GridIcon(props: IconProps) {
  return (
    <Base {...props}>
      <rect x="4" y="4" width="7" height="7" rx="1.4" />
      <rect x="13" y="4" width="7" height="7" rx="1.4" />
      <rect x="4" y="13" width="7" height="7" rx="1.4" />
      <rect x="13" y="13" width="7" height="7" rx="1.4" />
    </Base>
  );
}

export function ListIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M8 7h12M8 12h12M8 17h12M4.5 7h.01M4.5 12h.01M4.5 17h.01" />
    </Base>
  );
}

export function AlertIcon(props: IconProps) {
  return (
    <Base {...props}>
      <path d="M12 4 3.5 19h17z" />
      <path d="M12 9.5v4M12 16.4h.01" />
    </Base>
  );
}

export function InfoIcon(props: IconProps) {
  return (
    <Base {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="M12 11v5M12 7.8h.01" />
    </Base>
  );
}

export function UserIcon(props: IconProps) {
  return (
    <Base {...props}>
      <circle cx="12" cy="8.5" r="3.6" />
      <path d="M4.8 20c.7-3.4 3.6-5.2 7.2-5.2s6.5 1.8 7.2 5.2" />
    </Base>
  );
}

/**
 * Kompakte Gotama-Marke aus `docs/assets/gotama-mark-compact.svg`.
 * Unter 96 px entfällt die Umlaufbahn; übrig bleibt das G auf Pflaumenblau.
 */
export function SetupIcon(props: IconProps) {
  return (
    <Base {...props}>
      <circle cx="12" cy="12" r="8.5" />
      <path d="m15.5 8.5-2.2 4.8-4.8 2.2 2.2-4.8z" />
    </Base>
  );
}

export function MarkIcon({ size = 22, ...rest }: IconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 512 512"
      fill="none"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      <defs>
        <radialGradient id="gotama-mark-fade" cx="0.16" cy="0.1" r="0.9">
          <stop offset="0" stopColor="#FFFFFF" stopOpacity="0.1" />
          <stop offset="0.55" stopColor="#FFFFFF" stopOpacity="0.035" />
          <stop offset="1" stopColor="#FFFFFF" stopOpacity="0" />
        </radialGradient>
      </defs>
      <rect width="512" height="512" rx="112" fill="#3E3557" />
      <rect width="512" height="512" rx="112" fill="url(#gotama-mark-fade)" />
      <path
        d="M 357.12 154.88 A 143 143 0 1 0 399 256 L 318 256"
        fill="none"
        stroke="#FFFFFF"
        strokeWidth="54"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path d="M 306 170 L 306 342 L 170 256 Z" fill="#FFFFFF" />
    </svg>
  );
}

export const NAV_ICONS: Record<ViewId, (props: IconProps) => React.JSX.Element> = {
  calendar: CalendarIcon,
  mail: MailIcon,
  tasks: TasksIcon,
  drive: DriveIcon,
  docs: DocsIcon,
  search: SearchIcon,
  settings: SettingsIcon,
  setup: SetupIcon,
};
