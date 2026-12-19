import type { TFunction } from "i18next";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { EmptyState } from "../components/EmptyState";
import { GoogleIcon, type GoogleService } from "../components/GoogleIcon";
import {
  AlertIcon,
  InfoIcon,
  RefreshIcon,
  SearchIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import {
  type Cached,
  DesktopError,
  isDesktop,
  listCalendarEvents,
  listDriveFiles,
  listGmailMessages,
  listTaskLists,
  listTasks,
  type CalendarEventItem,
  type DriveFile,
  type MailMessage,
  type TaskItem,
  type TaskList,
} from "../lib/desktop";
import { errorText } from "../lib/errors";
import { formatMediumDate, formatNumber } from "../lib/format";
import { hrefForView, rememberView, viewBeforeSearch, type ViewId } from "../lib/navigation";
import { useConnection } from "../lib/useConnection";

type Phase = "loading" | "ready" | "error" | "disconnected";
type GroupId = "mail" | "calendar" | "drive" | "tasks";

interface Hit {
  id: string;
  group: GroupId;
  view: ViewId;
  title: string;
  meta: string;
  detail: string;
}

const GROUPS: {
  id: GroupId;
  view: ViewId;
  service: GoogleService;
}[] = [
  { id: "mail", view: "mail", service: "mail" },
  { id: "calendar", view: "calendar", service: "calendar" },
  { id: "drive", view: "drive", service: "drive" },
  { id: "tasks", view: "tasks", service: "tasks" },
];

function fileKind(mimeType: string, t: TFunction): string {
  if (mimeType === "application/vnd.google-apps.document") return t("search.fileKind.docs");
  if (mimeType === "application/vnd.google-apps.spreadsheet") return t("search.fileKind.sheets");
  if (mimeType === "application/vnd.google-apps.presentation") return t("search.fileKind.slides");
  if (mimeType === "application/vnd.google-apps.folder") return t("search.fileKind.folder");
  return t("search.fileKind.file");
}

function dataHits(
  mail: MailMessage[],
  calendar: CalendarEventItem[],
  drive: DriveFile[],
  t: TFunction,
): Hit[] {
  const mailHits: Hit[] = mail.map((entry) => ({
    id: `mail:${entry.id}`,
    group: "mail" as const,
    view: "mail" as const,
    title: entry.subject || t("search.noSubject"),
    meta: entry.from || t("search.unknownSender"),
    detail: entry.snippet || formatMediumDate(entry.date),
  }));

  const calendarHits: Hit[] = calendar.map((entry) => ({
    id: `calendar:${entry.id}`,
    group: "calendar" as const,
    view: "calendar" as const,
    title: entry.title || t("common.untitled"),
    meta: formatMediumDate(entry.start),
    detail: entry.location ?? "",
  }));

  const driveHits: Hit[] = drive.map((entry) => ({
    id: `drive:${entry.id}`,
    group: "drive" as const,
    view: "drive" as const,
    title: entry.name,
    meta: fileKind(entry.mimeType, t),
    detail: entry.modified
      ? t("common.modified", { date: formatMediumDate(entry.modified) })
      : "",
  }));

  return [...mailHits, ...calendarHits, ...driveHits];
}

function taskHits(lists: TaskList[], tasks: TaskItem[], t: TFunction): Hit[] {
  return tasks.map((task) => {
    const list = lists.find((entry) => entry.id === task.listId);
    return {
      id: `task:${task.listId}:${task.id}`,
      group: "tasks" as const,
      view: "tasks" as const,
      title: task.title || t("common.untitled"),
      meta: [list?.title, task.due ? formatMediumDate(task.due) : ""].filter(Boolean).join(" · "),
      detail: task.notes ?? "",
    };
  });
}

function matches(hit: Hit, needle: string): boolean {
  return `${hit.title} ${hit.meta} ${hit.detail}`.toLowerCase().includes(needle);
}

function ignoreServiceError<T>(caught: DesktopError, empty: T): Cached<T> {
  if (caught.code === "not_connected" || caught.code === "needs_reauth") throw caught;
  return { data: empty, fromCache: false, stale: false, updatedAt: null };
}

export function SearchPage() {
  const { t } = useTranslation();
  const { status, ready } = useConnection();
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<Hit[]>([]);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const connected = status?.connected ?? false;
  const desktop = isDesktop();

  const loadSeq = useRef(0);

  const load = useCallback(async (refresh = false) => {
    if (!isDesktop()) {
      setPhase("disconnected");
      return;
    }

    const seq = ++loadSeq.current;
    setError(null);
    if (!refresh) setPhase("loading");

    try {
      const [mailResult, calendarResult, driveResult, listsResult] = await Promise.all([
        listGmailMessages(refresh).catch((caught) => ignoreServiceError(caught, [])),
        listCalendarEvents(refresh).catch((caught) => ignoreServiceError(caught, [])),
        listDriveFiles(refresh).catch((caught) => ignoreServiceError(caught, [])),
        listTaskLists(refresh),
      ]);

      const mail = mailResult.data;
      const calendar = calendarResult.data;
      const drive = driveResult.data;
      const lists = listsResult.data;
      const collected: Hit[] = dataHits(mail, calendar, drive, t);

      const perList = await Promise.all(
        lists.map((list) =>
          listTasks(list.id, true, refresh)
            .then((result) => result.data)
            .catch(() => [] as TaskItem[]),
        ),
      );
      collected.push(...taskHits(lists, perList.flat(), t));

      if (seq !== loadSeq.current) return;
      setHits(collected);
      setPhase("ready");

      const stale =
        (mailResult.fromCache && mailResult.stale) ||
        (calendarResult.fromCache && calendarResult.stale) ||
        (driveResult.fromCache && driveResult.stale) ||
        (listsResult.fromCache && listsResult.stale);
      if (!refresh && stale) {
        void load(true);
      }
    } catch (caught) {
      if (seq !== loadSeq.current) return;
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
        return;
      }
      setError(caught);
      setPhase("error");
    }
  }, [t]);

  useEffect(() => {
    rememberView(viewBeforeSearch());
    if (ready && connected) void load();
    if (ready && !connected) setPhase("disconnected");
  }, [ready, connected, load]);

  useEffect(() => {
    inputRef.current?.focus();
  }, [ready]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        window.location.hash = hrefForView(viewBeforeSearch());
      }
    };

    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, []);

  const needle = query.trim().toLowerCase();
  const found = useMemo(
    () => (needle ? hits.filter((hit) => matches(hit, needle)) : []),
    [hits, needle],
  );

  return (
    <>
      <div className="search-bar">
        <label className="search search--wide">
          <SearchIcon size={16} />
          <input
            ref={inputRef}
            className="search__input"
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("search.placeholder")}
            aria-label={t("search.eyebrow")}
            disabled={!desktop || !connected}
          />
        </label>
        {connected ? (
          <button
            className="btn btn--secondary btn--sm"
            type="button"
            onClick={() => void load(true)}
            disabled={phase === "loading"}
          >
            <RefreshIcon size={15} />
            {phase === "loading" ? t("common.loading") : t("common.refresh")}
          </button>
        ) : null}
      </div>

      {error ? (
        <div className="banner banner--danger" role="alert">
          <span className="banner__icon">
            <AlertIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__text">{errorText(error, t, "search.loadFailed")}</p>
          </div>
        </div>
      ) : null}

      {!desktop ? (
        <Panel flush>
          <EmptyState
            icon={<InfoIcon size={22} />}
            title={t("common.desktopOnlyTitle")}
            text={t("search.browserOnly")}
          />
        </Panel>
      ) : !ready || phase === "loading" ? (
        <div className="skeleton-list" aria-busy="true" aria-label={t("search.loadingLabel")}>
          <div className="skeleton" />
          <div className="skeleton" />
          <div className="skeleton" />
        </div>
      ) : !connected ? (
        <Panel flush>
          <EmptyState
            icon={<InfoIcon size={22} />}
            title={t("common.disconnected")}
            text={t("search.disconnected")}
            action={
              <a className="btn btn--secondary btn--sm" href={hrefForView("settings")}>
                {t("common.toSettings")}
              </a>
            }
          />
        </Panel>
      ) : !needle ? (
        <Panel flush>
          <EmptyState
            icon={<SearchIcon size={22} />}
            title={t("search.empty.title")}
            text={t("search.empty.text", {
              count: hits.length,
              formattedCount: formatNumber(hits.length),
            })}
          />
        </Panel>
      ) : found.length === 0 ? (
        <Panel flush>
          <EmptyState
            icon={<SearchIcon size={22} />}
            title={t("search.noResults.title")}
            text={t("search.noResults.text", { query: query.trim() })}
          />
        </Panel>
      ) : (
        <>
          <p className="search-summary">
            {t("search.summary", {
              count: found.length,
              formattedCount: formatNumber(found.length),
              query: query.trim(),
            })}
          </p>
          {GROUPS.map((group) => {
            const groupHits = found.filter((hit) => hit.group === group.id);
            if (groupHits.length === 0) return null;
            const groupLabel = t(`nav.${group.id}.label`);

            return (
              <Panel
                key={group.id}
                title={groupLabel}
                hint={t("search.groupHits", {
                  count: groupHits.length,
                  formattedCount: formatNumber(groupHits.length),
                })}
                flush
              >
                <ul>
                  {groupHits.map((hit) => (
                    <li key={hit.id}>
                      <a className="search-row search-hit" href={hrefForView(hit.view)}>
                        <span className="search-row__top">
                          <strong>{hit.title}</strong>
                          <time>{hit.meta}</time>
                        </span>
                        <span className="search-row__from search-hit__service">
                          <GoogleIcon service={group.service} size={14} /> {groupLabel}
                        </span>
                        {hit.detail ? (
                          <span className="search-row__snippet">{hit.detail}</span>
                        ) : null}
                      </a>
                    </li>
                  ))}
                </ul>
              </Panel>
            );
          })}
        </>
      )}
    </>
  );
}
