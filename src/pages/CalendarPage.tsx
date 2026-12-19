import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import {
  AlertIcon,
  CalendarIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  PlusIcon,
  RefreshIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import { currentLocale } from "../i18n";
import {
  DesktopError,
  createCalendarEvent,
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

function parseDayKey(key: string): Date {
  return new Date(Number(key.slice(0, 4)), Number(key.slice(5, 7)) - 1, Number(key.slice(8, 10)));
}

function isDateOnly(value: string | null | undefined): value is string {
  return Boolean(value && value.length >= 10 && !value.includes("T"));
}

/** Alle Tage, an denen ein Termin sichtbar ist (mehrtägige Termine an jedem Tag). */
function eventDays(event: CalendarEventItem): string[] {
  if (event.allDay && isDateOnly(event.start)) {
    const startDate = parseDayKey(event.start.slice(0, 10));
    let endDate = isDateOnly(event.end) ? parseDayKey(event.end.slice(0, 10)) : addDays(startDate, 1);
    if (endDate <= startDate) endDate = addDays(startDate, 1);
    const days: string[] = [];
    for (let day = startDate; day < endDate; day = addDays(day, 1)) {
      days.push(localDayKey(day));
    }
    return days;
  }
  const startDate = new Date(event.start);
  if (Number.isNaN(startDate.getTime())) return [];
  const startDay = startOfDay(startDate);
  let lastDay = startDay;
  const endDate = event.end ? new Date(event.end) : null;
  if (endDate && !Number.isNaN(endDate.getTime()) && endDate > startDate) {
    const endDay = startOfDay(endDate);
    // Google speichert das Ende exklusiv: 00:00 am Folgetag gehört nicht mehr dazu.
    lastDay = sameDay(endDate, endDay) ? addDays(endDay, -1) : endDay;
  }
  if (lastDay < startDay) lastDay = startDay;
  const days: string[] = [];
  for (let day = startDay; day <= lastDay; day = addDays(day, 1)) {
    days.push(localDayKey(day));
  }
  return days;
}

/** Feiertage aus dem Google-Feiertagskalender bleiben aus der Terminliste heraus. */
function isHoliday(event: CalendarEventItem): boolean {
  if (event.eventType === "holiday") return true;
  if (/#holiday@/i.test(event.calendarId ?? "")) return true;
  return /feiertag|holiday|jours fériés|festivos|festività|feriados|feestdagen|święta|helgdagar|helligdage|helligdager|juhlapäiv|svátky|αργίες|tatil/i.test(
    event.calendarTitle ?? "",
  );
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

interface CreateForm {
  title: string;
  allDay: boolean;
  startDate: string;
  endDate: string;
  startTime: string;
  endTime: string;
  location: string;
  description: string;
  calendarId: string;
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
  const [selectedDay, setSelectedDay] = useState<Date>(() => new Date());
  const [calendars, setCalendars] = useState<CalendarInfo[]>([]);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const selectionInitialized = useRef(false);
  const [selectionReady, setSelectionReady] = useState(false);
  const [events, setEvents] = useState<CalendarEventItem[]>([]);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [selectedEvent, setSelectedEvent] = useState<CalendarEventItem | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [createForm, setCreateForm] = useState<CreateForm>({
    title: "",
    allDay: false,
    startDate: "",
    endDate: "",
    startTime: "09:00",
    endTime: "10:00",
    location: "",
    description: "",
    calendarId: "primary",
  });
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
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

  const loadCalendars = useCallback(async (refresh = false) => {
    if (!desktop || !connected) return;
    setError(null);
    try {
      const result = await listCalendars(refresh);
      const apply = (list: CalendarInfo[]) => {
        setCalendars(list);
        if (!selectionInitialized.current) {
          selectionInitialized.current = true;
          setSelectedIds(list.map((calendar) => calendar.id));
        } else {
          setSelectedIds((current) =>
            current.filter((id) => list.some((calendar) => calendar.id === id)),
          );
        }
        setSelectionReady(true);
      };
      apply(result.data);
      if (!refresh && result.fromCache && result.stale) {
        void listCalendars(true)
          .then((fresh) => {
            setCalendars(fresh.data);
          })
          .catch(() => {});
      }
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
  }, [ready, connected, desktop, loadCalendars]);

  const loadEvents = useCallback(async (ids: string[], refresh = false) => {
    if (!desktop || !connected) return;
    if (ids.length === 0) {
      setEvents([]);
      setPhase("ready");
      return;
    }
    const seq = ++eventsSeq.current;
    if (!refresh) setPhase("loading");
    setError(null);
    const window = rangeFor(mode, anchor);
    const request = {
      timeMin: window.start.toISOString(),
      timeMax: window.end.toISOString(),
      calendarIds: ids,
    };
    try {
      const result = await listCalendarRange({ ...request, refresh });
      if (seq !== eventsSeq.current) return;
      setEvents(result.data);
      setPhase("ready");
      if (!refresh && result.fromCache && result.stale) {
        void listCalendarRange({ ...request, refresh: true })
          .then((fresh) => {
            if (seq === eventsSeq.current) setEvents(fresh.data);
          })
          .catch(() => {
            // Lokale Termine bleiben stehen.
          });
      }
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
  }, [desktop, connected, mode, anchor]);

  useEffect(() => {
    if (!ready || !connected || !desktop || !selectionReady) return;
    void loadEvents(selectedIds, false);
  }, [ready, connected, desktop, selectionReady, selectedIds, loadEvents]);

  const refreshAll = () => {
    if (!connected || !desktop) return;
    void loadCalendars(true);
    if (selectedIds.length > 0) void loadEvents(selectedIds, true);
  };

  const toggleCalendar = (id: string) => {
    setSelectedIds((current) =>
      current.includes(id) ? current.filter((entry) => entry !== id) : [...current, id],
    );
  };

  const navigate = (direction: -1 | 1) => {
    const next =
      mode === "day"
        ? addDays(anchor, direction)
        : mode === "week"
          ? addDays(anchor, direction * 7)
          : new Date(anchor.getFullYear(), anchor.getMonth() + direction, 1);
    setAnchor(next);
    setSelectedDay(next);
  };

  const goToday = () => {
    const now = new Date();
    setAnchor(now);
    setSelectedDay(now);
  };

  const selectDay = (day: Date) => {
    setSelectedDay(day);
    if (mode === "month" && day.getMonth() !== startOfMonth(anchor).getMonth()) {
      setAnchor(day);
    }
  };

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
      for (const key of eventDays(event)) {
        const list = map.get(key) ?? [];
        list.push(event);
        map.set(key, list);
      }
    }
    for (const list of map.values()) {
      list.sort((left, right) => {
        if (left.allDay !== right.allDay) return left.allDay ? -1 : 1;
        return left.start.localeCompare(right.start);
      });
    }
    return map;
  }, [events]);

  const timelineEvents = useMemo(
    () => (eventsByDay.get(localDayKey(selectedDay)) ?? []).filter((event) => !isHoliday(event)),
    [eventsByDay, selectedDay],
  );

  const writableCalendars = useMemo(() => {
    const writable = calendars.filter(
      (calendar) =>
        calendar.primary ||
        calendar.accessRole === "owner" ||
        calendar.accessRole === "writer",
    );
    return writable.length > 0 ? writable : calendars;
  }, [calendars]);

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

  const openCreate = (day: Date) => {
    const key = localDayKey(day);
    const defaultCalendar =
      writableCalendars.find((calendar) => calendar.primary)?.id ??
      writableCalendars[0]?.id ??
      "primary";
    setCreateForm({
      title: "",
      allDay: false,
      startDate: key,
      endDate: key,
      startTime: "09:00",
      endTime: "10:00",
      location: "",
      description: "",
      calendarId: defaultCalendar,
    });
    setCreateError(null);
    setCreateOpen(true);
  };

  const submitCreate = async () => {
    if (!desktop || !connected || creating) return;
    const title = createForm.title.trim();
    if (!title) {
      setCreateError(t("calendar.create.titleRequired"));
      return;
    }
    if (!createForm.startDate || !createForm.endDate) {
      setCreateError(t("calendar.create.rangeInvalid"));
      return;
    }
    let start: string;
    let end: string;
    if (createForm.allDay) {
      if (createForm.endDate < createForm.startDate) {
        setCreateError(t("calendar.create.rangeInvalid"));
        return;
      }
      start = createForm.startDate;
      // Die Anzeige fragt das letzte Datum ab, die API erwartet das Ende exklusiv.
      end = localDayKey(addDays(parseDayKey(createForm.endDate), 1));
    } else {
      if (!createForm.startTime || !createForm.endTime) {
        setCreateError(t("calendar.create.rangeInvalid"));
        return;
      }
      const startDate = new Date(`${createForm.startDate}T${createForm.startTime}:00`);
      const endDate = new Date(`${createForm.endDate}T${createForm.endTime}:00`);
      if (
        Number.isNaN(startDate.getTime()) ||
        Number.isNaN(endDate.getTime()) ||
        endDate <= startDate
      ) {
        setCreateError(t("calendar.create.rangeInvalid"));
        return;
      }
      start = startDate.toISOString();
      end = endDate.toISOString();
    }
    setCreating(true);
    setCreateError(null);
    try {
      const created = await createCalendarEvent({
        calendarId: createForm.calendarId,
        title,
        start,
        end,
        allDay: createForm.allDay,
        location: createForm.location.trim() || null,
        description: createForm.description.trim() || null,
      });
      setEvents((current) => [
        ...current.filter(
          (entry) => !(entry.id === created.id && entry.calendarId === created.calendarId),
        ),
        created,
      ]);
      const createdCalendar = created.calendarId;
      const nextIds =
        createdCalendar && !selectedIds.includes(createdCalendar)
          ? [...selectedIds, createdCalendar]
          : selectedIds;
      if (nextIds !== selectedIds) setSelectedIds(nextIds);
      const createdDay =
        created.allDay && isDateOnly(created.start)
          ? parseDayKey(created.start.slice(0, 10))
          : new Date(created.start);
      if (!Number.isNaN(createdDay.getTime())) {
        setSelectedDay(createdDay);
        if (
          mode === "month" &&
          (createdDay.getMonth() !== anchor.getMonth() ||
            createdDay.getFullYear() !== anchor.getFullYear())
        ) {
          setAnchor(createdDay);
        }
      }
      setCreateOpen(false);
      void loadEvents(nextIds, true);
    } catch (caught) {
      setCreateError(errorText(caught, t, "calendar.create.failed"));
    } finally {
      setCreating(false);
    }
  };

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
            onClick={refreshAll}
            disabled={!connected}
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
                    onClick={refreshAll}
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
                      const selected = sameDay(day, selectedDay);
                      const classes = ["cal-cell"];
                      if (outside) classes.push("cal-cell--out");
                      if (current) classes.push("cal-cell--today");
                      if (selected) classes.push("cal-cell--selected");
                      if (mode === "day") classes.push("cal-cell--day");
                      const dayEvents = eventsByDay.get(localDayKey(day)) ?? [];

                      return (
                        <div
                          key={day.toISOString()}
                          className={classes.join(" ")}
                          role="gridcell"
                          tabIndex={0}
                          aria-label={dayLabel.format(day)}
                          aria-current={current ? "date" : undefined}
                          aria-selected={selected}
                          onClick={() => selectDay(day)}
                          onKeyDown={(keyEvent) => {
                            if (keyEvent.target !== keyEvent.currentTarget) return;
                            if (keyEvent.key === "Enter" || keyEvent.key === " ") {
                              keyEvent.preventDefault();
                              selectDay(day);
                            }
                          }}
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

          <Panel title={longDate.format(selectedDay)} flush>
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
                <div className="cal-timeline-head">
                  <button
                    className="btn btn--primary btn--sm"
                    type="button"
                    onClick={() => openCreate(selectedDay)}
                    disabled={!connected || !desktop}
                  >
                    <PlusIcon size={15} />
                    {t("calendar.create.button")}
                  </button>
                </div>
                {phase === "loading" && events.length === 0 ? (
                  <div className="skeleton-list" aria-busy="true">
                    <div className="skeleton skeleton--title" />
                    <div className="skeleton" />
                  </div>
                ) : timelineEvents.length === 0 ? (
                  <EmptyState
                    icon={<CalendarIcon size={22} />}
                    title={t("calendar.emptyDay.title")}
                    text={t("calendar.emptyDay.text")}
                  />
                ) : (
                  <ol className="cal-timeline">
                    {timelineEvents.map((event) => {
                      const color = validColor(event.color);
                      const startDate = new Date(event.start);
                      const endDate = event.end ? new Date(event.end) : null;
                      const validStart = !Number.isNaN(startDate.getTime());
                      const validEnd = Boolean(endDate && !Number.isNaN(endDate.getTime()));
                      const timeLabel = event.allDay
                        ? t("calendar.allDay")
                        : validStart
                          ? timeFormat.format(startDate)
                          : event.start;
                      const endLabel =
                        !event.allDay && validEnd && endDate
                          ? sameDay(startDate, endDate)
                            ? timeFormat.format(endDate)
                            : `${monthFormat.format(endDate)} ${endDate.getDate()}, ${timeFormat.format(endDate)}`
                          : "";
                      return (
                        <li key={`${event.calendarId ?? ""}-${event.id}-${event.start}`}>
                          <button
                            type="button"
                            className="cal-timeline-row"
                            onClick={() => openEvent(event)}
                          >
                            <span className="cal-timeline-row__time">
                              <span className="cal-timeline-row__start">{timeLabel}</span>
                              {endLabel ? (
                                <span className="cal-timeline-row__end">{endLabel}</span>
                              ) : null}
                            </span>
                            <span className="cal-timeline-row__rail" aria-hidden="true">
                              <span
                                className="cal-timeline-row__dot"
                                style={color ? { backgroundColor: color } : undefined}
                              />
                            </span>
                            <span className="cal-timeline-row__main">
                              <span className="cal-timeline-row__title">
                                {event.title || t("common.untitled")}
                              </span>
                              {event.location ? (
                                <span className="cal-timeline-row__meta">{event.location}</span>
                              ) : null}
                              {event.calendarTitle ? (
                                <span className="cal-timeline-row__calendar">
                                  <span
                                    className="cal-calendar__dot"
                                    style={color ? { backgroundColor: color } : undefined}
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
                  </ol>
                )}
              </div>
            </div>
          </Panel>
        </div>
      )}

      <Dialog
        open={createOpen}
        title={t("calendar.create.title")}
        onClose={() => {
          if (!creating) setCreateOpen(false);
        }}
        actions={
          <>
            <button
              className="btn btn--secondary"
              type="button"
              onClick={() => setCreateOpen(false)}
              disabled={creating}
            >
              {t("common.cancel")}
            </button>
            <button
              className="btn btn--primary"
              type="button"
              onClick={() => void submitCreate()}
              disabled={creating}
            >
              {creating ? t("calendar.create.saving") : t("calendar.create.save")}
            </button>
          </>
        }
      >
        <div className="cal-create">
          {createError ? (
            <div className="banner banner--danger banner--inline" role="alert">
              <p className="banner__text">{createError}</p>
            </div>
          ) : null}
          <label className="field">
            <span className="field__label">{t("calendar.create.eventTitle")}</span>
            <input
              className="input"
              type="text"
              value={createForm.title}
              onChange={(changeEvent) =>
                setCreateForm((current) => ({ ...current, title: changeEvent.target.value }))
              }
              placeholder={t("calendar.create.titlePlaceholder")}
              data-autofocus
            />
          </label>
          <label className="cal-check">
            <input
              type="checkbox"
              checked={createForm.allDay}
              onChange={(changeEvent) =>
                setCreateForm((current) => ({ ...current, allDay: changeEvent.target.checked }))
              }
            />
            <span>{t("calendar.create.allDay")}</span>
          </label>
          <div className="cal-create__row">
            <label className="field">
              <span className="field__label">{t("calendar.create.startDate")}</span>
              <input
                className="input"
                type="date"
                value={createForm.startDate}
                onChange={(changeEvent) =>
                  setCreateForm((current) => ({
                    ...current,
                    startDate: changeEvent.target.value,
                    endDate:
                      current.endDate < changeEvent.target.value
                        ? changeEvent.target.value
                        : current.endDate,
                  }))
                }
              />
            </label>
            {!createForm.allDay ? (
              <label className="field">
                <span className="field__label">{t("calendar.create.startTime")}</span>
                <input
                  className="input"
                  type="time"
                  value={createForm.startTime}
                  onChange={(changeEvent) =>
                    setCreateForm((current) => ({ ...current, startTime: changeEvent.target.value }))
                  }
                />
              </label>
            ) : null}
          </div>
          <div className="cal-create__row">
            <label className="field">
              <span className="field__label">{t("calendar.create.endDate")}</span>
              <input
                className="input"
                type="date"
                value={createForm.endDate}
                min={createForm.startDate}
                onChange={(changeEvent) =>
                  setCreateForm((current) => ({ ...current, endDate: changeEvent.target.value }))
                }
              />
            </label>
            {!createForm.allDay ? (
              <label className="field">
                <span className="field__label">{t("calendar.create.endTime")}</span>
                <input
                  className="input"
                  type="time"
                  value={createForm.endTime}
                  onChange={(changeEvent) =>
                    setCreateForm((current) => ({ ...current, endTime: changeEvent.target.value }))
                  }
                />
              </label>
            ) : null}
          </div>
          <label className="field">
            <span className="field__label">{t("calendar.create.calendar")}</span>
            <select
              className="input"
              value={createForm.calendarId}
              onChange={(changeEvent) =>
                setCreateForm((current) => ({ ...current, calendarId: changeEvent.target.value }))
              }
            >
              {writableCalendars.map((calendar) => (
                <option key={calendar.id} value={calendar.id}>
                  {calendar.summary || calendar.id}
                </option>
              ))}
            </select>
          </label>
          <label className="field">
            <span className="field__label">{t("calendar.create.location")}</span>
            <input
              className="input"
              type="text"
              value={createForm.location}
              onChange={(changeEvent) =>
                setCreateForm((current) => ({ ...current, location: changeEvent.target.value }))
              }
            />
          </label>
          <label className="field">
            <span className="field__label">{t("calendar.create.description")}</span>
            <textarea
              className="input input--area"
              rows={3}
              value={createForm.description}
              onChange={(changeEvent) =>
                setCreateForm((current) => ({ ...current, description: changeEvent.target.value }))
              }
            />
          </label>
        </div>
      </Dialog>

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
