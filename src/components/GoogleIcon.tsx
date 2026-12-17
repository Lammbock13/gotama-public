import calendarIcon from "../assets/google/calendar.svg";
import docsIcon from "../assets/google/docs.svg";
import driveIcon from "../assets/google/drive.svg";
import gmailIcon from "../assets/google/gmail.svg";
import tasksIcon from "../assets/google/tasks.svg";

export type GoogleService = "mail" | "calendar" | "tasks" | "drive" | "docs";

const ICONS: Record<GoogleService, string> = {
  mail: gmailIcon,
  calendar: calendarIcon,
  tasks: tasksIcon,
  drive: driveIcon,
  docs: docsIcon,
};

/**
 * Offizielle Markenzeichen der Google-Dienste in ihren Originalfarben.
 * Sie kennzeichnen ausschließlich den jeweiligen Dienst, nicht Gotama.
 */
export function GoogleIcon({
  service,
  size = 20,
  className,
}: {
  service: GoogleService;
  size?: number;
  className?: string;
}) {
  const classes = className ? `google-icon ${className}` : "google-icon";
  return (
    <span className={classes} style={{ width: size, height: size }} aria-hidden="true">
      <img src={ICONS[service]} alt="" draggable={false} />
    </span>
  );
}
