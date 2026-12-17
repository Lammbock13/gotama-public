import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import {
  AlertIcon,
  CalendarIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  RefreshIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import { currentLocale } from "../i18n";
import {
  DesktopError,
  isDesktop,
  listCalendarRange,
  listCalendars,
  type CalendarEventItem,
  type CalendarInfo,
} from "../lib/desktop";
import { errorText } from "../lib/errors";
import { formatMonthYear } from "../lib/format";
import { hrefForView } from "../lib/navigation";
import { useConnection } from "../lib/useConnection";
import { useMobileLayout } from "../lib/useMobile";

type CalendarMode = "month" | "week" | "day";
type Phase = "loading" | "ready" | "error" | "disconnected";

const WEEKDAYS = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
] as const;

function startOfDay(date: Date): Date {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}

function addDays(date: Date, days: number): Date {
  const next = new Date(date);
  next.setDate(next.getDate() + days);
  return next;
}

function startOfWeek(date: Date): Date {
  const day = startOfDay(date);
  const offset = (day.getDay() + 6) % 7;
  return addDays(day, -offset);
}

function startOfMonth(date: Date): Date {
  return new Date(date.getFullYear(), date.getMonth(), 1);
}

function buildMonth(firstOfMonth: Date): Date[] {
  const start = startOfWeek(firstOfMonth);
  return Array.from({ length: 42 }, (_, index) => addDays(start, index));
}

function sameDay(a: Date, b: Date): boolean {
  return (
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate()
  );
}

function localDayKey(value: Date | string): string {
  const date = typeof value === "string" ? new Date(value) : value;
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${day}`;
}

function eventDayKey(event: CalendarEventItem): string {
  if (event.allDay && event.start.length >= 10 && !event.start.includes("T")) {
    return event.start.slice(0, 10);
  }
  return localDayKey(event.start);
}

function validColor(value: string | null | undefined): string | undefined {
  return value && /^#[0-9a-fA-F]{6}$/.test(value) ? value : undefined;
}

function rangeFor(mode: CalendarMode, anchor: Date): { start: Date; end: Date } {
  if (mode === "day") {
    const start = startOfDay(anchor);
    return { start, end: addDays(start, 1) };
  }
  if (mode === "week") {
    const start = startOfWeek(anchor);
    return { start, end: addDays(start, 7) };
  }
  const start = startOfWeek(startOfMonth(anchor));
  return { start, end: addDays(start, 42) };
}

export function CalendarPage() {
  const { t } = useTranslation();
  const locale = currentLocale();
  const desktop = isDesktop();
  const { status, ready } = useConnection();
  const mobile = useMobileLayout();
  const connected = status?.connected ?? false;

  const [mode, setMode] = useState<CalendarMode>("month");
  const [anchor, setAnchor] = useState<Date>(() => new Date());
  const [calendars, setCalendars] = useState<CalendarInfo[]>([]);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const selectionInitialized = useRef(false);
  const [selectionReady, setSelectionReady] = useState(false);
  const [events, setEvents] = useState<CalendarEventItem[]>([]);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [selectedEvent, setSelectedEvent] = useState<CalendarEventItem | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const eventsSeq = useRef(0);

  const today = useMemo(() => new Date(), []);

  useEffect(() => {
    if (!ready) return;
    if (!desktop || !connected) {
      setPhase("disconnected");
      setCalendars([]);
      setEvents([]);
    }
  }, [ready, desktop, connected]);

  const loadCalendars = useCallback(async () => {
    if (!desktop || !connected) return;
    setPhase("loading");
    setError(null);
    try {
      const result = await listCalendars();
      setCalendars(result);
      if (!selectionInitialized.current) {
        selectionInitialized.current = true;
        setSelectedIds(result.map((calendar) => calendar.id));
      } else {
        setSelectedIds((current) =>
          current.filter((id) => result.some((calendar) => calendar.id === id)),
        );
      }
      setSelectionReady(true);
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
      } else {
        setError(caught);
        setPhase("error");
      }
    }
  }, [desktop, connected]);

  useEffect(() => {
    if (!ready || !connected || !desktop) return;
    void loadCalendars();
  }, [ready, connected, desktop, reloadKey, loadCalendars]);

  const loadEvents = useCallback(async () => {
    if (!desktop || !connected || !selectionReady) return;
    if (selectedIds.length === 0) {
      setEvents([]);
      setPhase("ready");
      return;
    }
    const seq = ++eventsSeq.current;
    setPhase("loading");
    setError(null);
    try {
      const result = await listCalendarRange({
        timeMin: rangeFor(mode, anchor).start.toISOString(),
        timeMax: rangeFor(mode, anchor).end.toISOString(),
        calendarIds: selectedIds,
      });
      if (seq !== eventsSeq.current) return;
      setEvents(result);
      setPhase("ready");
    } catch (caught) {
      if (seq !== eventsSeq.current) return;
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
      } else {
        setError(caught);
        setPhase("error");
      }
    }
  }, [desktop, connected, selectionReady, selectedIds, mode, anchor]);

  useEffect(() => {
    if (!ready || !connected || !desktop) return;
    void loadEvents();
  }, [ready, connected, desktop, loadEvents, reloadKey]);

  const toggleCalendar = (id: string) => {
    setSelectedIds((current) =>
      current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id],
    );
  };

  const navigate = (direction: -1 | 1) => {
    setAnchor((current) => {
      if (mode === "day") return addDays(current, direction);
      if (mode === "week") return addDays(current, direction * 7);
      return new Date(current.getFullYear(), current.getMonth() + direction, 1);
    });
  };

  const goToday = () => setAnchor(new Date());

  const heading = useMemo(() => {
    if (mode === "month") return formatMonthYear(anchor);
    if (mode === "week") {
      const weekStart = startOfWeek(anchor);
      const weekEnd = addDays(weekStart, 6);
      const format = new Intl.DateTimeFormat(locale, {
        day: "numeric",
        month: "short",
        year: "numeric",
      });
      return format.formatRange(weekStart, weekEnd);
    }
    return new Intl.DateTimeFormat(locale, {
      weekday: "long",
      day: "numeric",
      month: "long",
      year: "numeric",
    }).format(anchor);
  }, [mode, anchor, locale]);

  const dayLabel = useMemo(
    () =>
      new Intl.DateTimeFormat(locale, {
        weekday: "long",
        day: "numeric",
        month: "long",
      }),
    [locale],
  );
  const timeFormat = useMemo(
    () => new Intl.DateTimeFormat(locale, { hour: "2-digit", minute: "2-digit" }),
    [locale],
  );
  const monthFormat = useMemo(
    () => new Intl.DateTimeFormat(locale, { month: "short" }),
    [locale],
  );
  const longDate = useMemo(
    () => new Intl.DateTimeFormat(locale, { dateStyle: "full" }),
    [locale],
  );

  const eventsByDay = useMemo(() => {
    const map = new Map<string, CalendarEventItem[]>();
    for (const event of events) {
      const key = eventDayKey(event);
      const list = map.get(key) ?? [];
      list.push(event);
      map.set(key, list);
    }
    return map;
  }, [events]);

  const gridDays = useMemo(() => {
    if (mode === "month") return buildMonth(anchor);
    if (mode === "week") {
      const weekStart = startOfWeek(anchor);
      return Array.from({ length: 7 }, (_, index) => addDays(weekStart, index));
    }
    return [startOfDay(anchor)];
  }, [mode, anchor]);

  const weeks = useMemo(() => {
    if (mode === "month") {
      return Array.from({ length: 6 }, (_, index) =>
        gridDays.slice(index * 7, index * 7 + 7),
      );
    }
    return [gridDays];
  }, [mode, gridDays]);

  const openEvent = (event: CalendarEventItem) => setSelectedEvent(event);

  const eventTime = (event: CalendarEventItem) => {
    if (event.allDay) return t("calendar.allDay");
    const startDate = new Date(event.start);
    if (Number.isNaN(startDate.getTime())) return event.start;
    const endDate = event.end ? new Date(event.end) : null;
    const startText = timeFormat.format(startDate);
    if (endDate && !Number.isNaN(endDate.getTime()) && !sameDay(startDate, endDate)) {
      return `${startText} – ${longDate.format(endDate)} ${timeFormat.format(endDate)}`;
    }
    return endDate && !Number.isNaN(endDate.getTime())
      ? `${startText} – ${timeFormat.format(endDate)}`
      : startText;
  };

  const renderChip = (event: CalendarEventItem) => {
    const color = validColor(event.color);
    const label = event.title || t("common.untitled");
    if (mobile && mode === "month") {
      return (
        <span
          key={`${event.calendarId ?? ""}-${event.id}-${event.start}`}
          className="cal-event-bar"
          style={color ? { backgroundColor: color } : undefined}
          aria-hidden="true"
        />
      );
    }
    const style = color
      ? ({ borderLeftColor: color, "--event-color": color } as CSSProperties)
      : undefined;
    return (
      <button
        type="button"
        className="cal-event-chip"
        key={`${event.calendarId ?? ""}-${event.id}-${event.start}`}
        style={style}
        onClick={(clickEvent) => {
          clickEvent.stopPropagation();
          openEvent(event);
        }}
        title={label}
        aria-label={label}
      >
        {label}
      </button>
    );
  };

  return (
    <>
      <div className="page-toolbar calendar-toolbar">
        <div className="segmented" role="group" aria-label={t("calendar.view")}>
          {(["month", "week", "day"] as CalendarMode[]).map((entry) => (
            <button
              key={entry}
              className={mode === entry ? "segment segment--active" : "segment"}
              type="button"
              aria-pressed={mode === entry}
              onClick={() => setMode(entry)}
            >
              {t(`calendar.${entry}`)}
            </button>
          ))}
        </div>
        <div className="calendar-toolbar__actions">
          <button
            className="btn btn--ghost btn--icon"
            type="button"
            onClick={() => setReloadKey((value) => value + 1)}
            disabled={!connected || phase === "loading"}
            aria-label={t("common.refresh")}
            title={t("common.refresh")}
          >
            <RefreshIcon size={16} />
          </button>
        </div>
      </div>

      {phase === "disconnected" ? (
        <Panel flush>
          <EmptyState
            icon={<CalendarIcon size={24} />}
            title={t("common.disconnected")}
            text={t("calendar.disconnected")}
            action={
              <a className="btn btn--primary" href={hrefForView("settings")}>
                {t("common.toSettings")}
              </a>
            }
          />
        </Panel>
      ) : (
        <div className="calendar-layout">
          <Panel flush className={`calendar-panel calendar-panel--${mode}`}>
            <div className="cal-toolbar">
              <div className="cal-nav">
                <button
                  className="btn btn--ghost btn--icon"
                  type="button"
                  onClick={() => navigate(-1)}
                  aria-label={t("calendar.previous")}
                  title={t("calendar.previous")}
                >
                  <ChevronLeftIcon size={17} />
                </button>
                <button
                  className="btn btn--ghost btn--icon"
                  type="button"
                  onClick={() => navigate(1)}
                  aria-label={t("calendar.next")}
                  title={t("calendar.next")}
                >
                  <ChevronRightIcon size={17} />
                </button>
              </div>
              <h2 className="cal-month">{heading}</h2>
              <button className="btn btn--secondary btn--sm" type="button" onClick={goToday}>
                {t("calendar.today")}
              </button>
            </div>

            {error ? (
              <div className="banner banner--danger banner--inline" role="alert">
                <span className="banner__icon">
                  <AlertIcon size={16} />
                </span>
                <div className="banner__main">
                  <p className="banner__text">{errorText(error, t, "calendar.loadFailed")}</p>
                  <button
                    className="btn btn--secondary btn--sm"
                    type="button"
                    onClick={() => setReloadKey((value) => value + 1)}
                  >
                    {t("common.retry")}
                  </button>
                </div>
              </div>
            ) : null}

            {mode !== "day" ? (
              <div className="cal-weekdays" aria-hidden="true">
                {WEEKDAYS.map((day) => (
                  <span key={day}>{t(`calendar.weekdays.${day}`)}</span>
                ))}
              </div>
            ) : null}

            {phase === "loading" && events.length === 0 ? (
              <div className="skeleton-list" aria-busy="true" aria-label={t("calendar.loadingLabel")}>
                <div className="skeleton" />
                <div className="skeleton skeleton--title" />
                <div className="skeleton skeleton--short" />
              </div>
            ) : (
              <div
                className={
                  mode === "month"
                    ? "cal-grid"
                    : mode === "week"
                      ? "cal-grid cal-grid--week"
                      : "cal-grid cal-grid--day"
                }
                role="grid"
                aria-label={heading}
              >
                {weeks.map((week) => (
                  <div className="cal-week" role="row" key={week[0].toISOString()}>
                    {week.map((day) => {
                      const outside =
                        mode === "month" && day.getMonth() !== startOfMonth(anchor).getMonth();
                      const current = sameDay(day, today);
                      const classes = ["cal-cell"];
                      if (outside) classes.push("cal-cell--out");
                      if (current) classes.push("cal-cell--today");
                      if (mode === "day") classes.push("cal-cell--day");
                      const dayEvents = eventsByDay.get(localDayKey(day)) ?? [];

                      return (
                        <div
                          key={day.toISOString()}
                          className={classes.join(" ")}
                          role="gridcell"
                          aria-label={dayLabel.format(day)}
                          aria-current={current ? "date" : undefined}
                        >
                          <span className="cal-cell__head">
                            <span className="cal-day">{day.getDate()}</span>
                            {mode === "day" ? (
                              <span className="cal-day-name">{dayLabel.format(day)}</span>
                            ) : null}
                            {mode === "week" ? (
                              <span className="cal-day-name">
                                {t(`calendar.weekdays.${WEEKDAYS[(day.getDay() + 6) % 7]}`)}
                              </span>
                            ) : null}
                          </span>
                          {dayEvents.slice(0, mode === "month" ? 3 : 6).map(renderChip)}
                          {dayEvents.length > (mode === "month" ? 3 : 6) ? (
                            <span className="cal-more">
                              {t("calendar.more", { count: dayEvents.length - (mode === "month" ? 3 : 6) })}
                            </span>
                          ) : null}
                        </div>
                      );
                    })}
                  </div>
                ))}
              </div>
            )}
          </Panel>

          <Panel title={t("calendar.events")} hint={heading} flush>
            <div className="cal-side">
              <div className="cal-calendars">
                <p className="cal-section-label">{t("calendar.calendars")}</p>
                {calendars.length === 0 ? (
                  <p className="cal-empty-note">{t("calendar.noCalendars")}</p>
                ) : (
                  <ul className="cal-calendar-list">
                    {calendars.map((calendar) => {
                      const active = selectedIds.includes(calendar.id);
                      const color = validColor(calendar.backgroundColor);
                      return (
                        <li key={calendar.id}>
                          <button
                            type="button"
                            className={active ? "cal-calendar cal-calendar--active" : "cal-calendar"}
                            aria-pressed={active}
                            onClick={() => toggleCalendar(calendar.id)}
                          >
                            <span
                              className="cal-calendar__dot"
                              style={color ? { backgroundColor: color } : undefined}
                              aria-hidden="true"
                            />
                            <span className="cal-calendar__name">
                              {calendar.summary || calendar.id}
                            </span>
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>

              <div className="cal-events">
                {phase === "loading" && events.length === 0 ? (
                  <div className="skeleton-list" aria-busy="true">
                    <div className="skeleton skeleton--title" />
                    <div className="skeleton" />
                  </div>
                ) : events.length === 0 ? (
                  <EmptyState
                    icon={<CalendarIcon size={22} />}
                    title={t("calendar.empty.title")}
                    text={t("calendar.empty.text")}
                  />
                ) : (
                  <ul className="cal-event-list">
                    {events.map((event) => {
                      const startDate = new Date(event.start);
                      const validDate = !Number.isNaN(startDate.getTime());
                      return (
                        <li key={`${event.calendarId ?? ""}-${event.id}-${event.start}`}>
                          <button
                            type="button"
                            className="cal-event-row"
                            onClick={() => openEvent(event)}
                          >
                            <span className="cal-event-row__date">
                              <span className="cal-event-row__day">
                                {event.allDay && event.start.length >= 10
                                  ? Number(event.start.slice(8, 10))
                                  : validDate
                                    ? startDate.getDate()
                                    : ""}
                              </span>
                              <span className="cal-event-row__month">
                                {event.allDay && event.start.length >= 10
                                  ? monthFormat.format(
                                      new Date(
                                        Number(event.start.slice(0, 4)),
                                        Number(event.start.slice(5, 7)) - 1,
                                        Number(event.start.slice(8, 10)),
                                      ),
                                    )
                                  : validDate
                                    ? monthFormat.format(startDate)
                                    : ""}
                              </span>
                            </span>
                            <span className="cal-event-row__main">
                              <span className="cal-event-row__title">
                                {event.title || t("common.untitled")}
                              </span>
                              <span className="cal-event-row__meta">
                                {[eventTime(event), event.location ?? ""]
                                  .filter(Boolean)
                                  .join(" · ")}
                              </span>
                              {event.calendarTitle ? (
                                <span className="cal-event-row__calendar">
                                  <span
                                    className="cal-calendar__dot"
                                    style={
                                      validColor(event.color)
                                        ? { backgroundColor: validColor(event.color) }
                                        : undefined
                                    }
                                    aria-hidden="true"
                                  />
                                  {event.calendarTitle}
                                </span>
                              ) : null}
                            </span>
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>
            </div>
          </Panel>
        </div>
      )}

      <Dialog
        open={selectedEvent !== null}
        title={selectedEvent?.title || t("common.untitled")}
        onClose={() => setSelectedEvent(null)}
        actions={
          <button
            className="btn btn--secondary"
            type="button"
            onClick={() => setSelectedEvent(null)}
            data-autofocus
          >
            {t("calendar.closeDetails")}
          </button>
        }
      >
        {selectedEvent ? (
          <dl className="event-details">
            <dt>{t("calendar.details.time")}</dt>
            <dd>
              {(() => {
                const startDate = new Date(selectedEvent.start);
                const dateLabel =
                  selectedEvent.allDay && selectedEvent.start.length >= 10
                    ? longDate.format(
                        new Date(
                          Number(selectedEvent.start.slice(0, 4)),
                          Number(selectedEvent.start.slice(5, 7)) - 1,
                          Number(selectedEvent.start.slice(8, 10)),
                        ),
                      )
                    : Number.isNaN(startDate.getTime())
                      ? selectedEvent.start
                      : longDate.format(startDate);
                return `${dateLabel} · ${eventTime(selectedEvent)}`;
              })()}
            </dd>
            {selectedEvent.calendarTitle ? (
              <>
                <dt>{t("calendar.details.calendar")}</dt>
                <dd>{selectedEvent.calendarTitle}</dd>
              </>
            ) : null}
            {selectedEvent.location ? (
              <>
                <dt>{t("calendar.details.location")}</dt>
                <dd>{selectedEvent.location}</dd>
              </>
            ) : null}
            {selectedEvent.description ? (
              <>
                <dt>{t("calendar.details.description")}</dt>
                <dd className="event-details__text">{selectedEvent.description}</dd>
              </>
            ) : null}
          </dl>
        ) : null}
      </Dialog>
    </>
  );
}
