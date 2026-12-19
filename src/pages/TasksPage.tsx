import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import {
  CalendarIcon,
  CheckIcon,
  PencilIcon,
  PlusIcon,
  RefreshIcon,
  TasksIcon,
  TrashIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import {
  createTask,
  deleteTask,
  DesktopError,
  getConnectionStatus,
  isDesktop,
  listTaskLists,
  listTasks,
  setTaskCompleted,
  updateTask,
  type TaskItem,
  type TaskList,
} from "../lib/desktop";
import { errorText } from "../lib/errors";
import { formatDue, formatNumber, todayIso } from "../lib/format";
import { hrefForView } from "../lib/navigation";

type Phase = "loading" | "ready" | "error" | "disconnected";

interface TaskDraft {
  title: string;
  notes: string;
  due: string;
}

const EMPTY_DRAFT: TaskDraft = { title: "", notes: "", due: "" };

function isOverdue(task: TaskItem): boolean {
  if (!task.due || task.status === "completed") return false;
  return task.due.slice(0, 10) < todayIso();
}

/** Notiz einer Aufgabe: gekürzt sichtbar, auf Klick vollständig lesbar. */
function TaskNotes({ text }: { text: string }) {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(false);
  const [truncated, setTruncated] = useState(false);
  const node = useRef<HTMLParagraphElement>(null);

  useEffect(() => {
    const element = node.current;
    if (!element) return;

    const measure = () => {
      if (expanded) return;
      setTruncated(element.scrollHeight > element.clientHeight + 1);
    };

    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [text, expanded]);

  return (
    <>
      <p
        ref={node}
        className={expanded ? "task-notes task-notes--expanded" : "task-notes"}
      >
        {text}
      </p>
      {truncated || expanded ? (
        <button
          type="button"
          className="task-notes__toggle"
          aria-expanded={expanded}
          onClick={() => setExpanded((open) => !open)}
        >
          {expanded ? t("tasks.showLess") : t("tasks.showMore")}
        </button>
      ) : null}
    </>
  );
}

export function TasksPage() {
  const { t } = useTranslation();
  const [lists, setLists] = useState<TaskList[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [tasks, setTasks] = useState<TaskItem[]>([]);
  const [showCompleted, setShowCompleted] = useState(false);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState<TaskDraft | null>(null);
  const [editing, setEditing] = useState<TaskItem | null>(null);
  const [pendingDelete, setPendingDelete] = useState<TaskItem | null>(null);

  const loadLists = useCallback(async (refresh = false) => {
    if (!isDesktop()) {
      setPhase("disconnected");
      return;
    }

    setError(null);

    try {
      const connection = await getConnectionStatus();

      if (!connection || !connection.connected) {
        setPhase("disconnected");
        return;
      }

      const apply = (result: TaskList[]) => {
        setLists(result);
        setSelectedId((current) => {
          if (current && result.some((list) => list.id === current)) return current;
          return result[0]?.id ?? null;
        });
        setPhase("ready");
      };

      const result = await listTaskLists(refresh);
      apply(result.data);
      if (!refresh && result.fromCache && result.stale) {
        void listTaskLists(true)
          .then((fresh) => apply(fresh.data))
          .catch(() => {
            // Lokale Listen bleiben stehen.
          });
      }
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
        return;
      }
      setError(caught);
      setPhase("error");
    }
  }, []);

  const loadTasks = useCallback(async (listId: string, includeCompleted: boolean, refresh = false) => {
    if (!refresh) setPhase("loading");
    setError(null);
    // Alte Aufgaben der vorigen Liste nicht unter der neuen Überschrift zeigen.
    if (!refresh) setTasks([]);

    try {
      const result = await listTasks(listId, includeCompleted, refresh);
      setTasks(result.data);
      setPhase("ready");
      if (!refresh && result.fromCache && result.stale) {
        void listTasks(listId, includeCompleted, true)
          .then((fresh) => setTasks(fresh.data))
          .catch(() => {
            // Lokale Aufgaben bleiben stehen.
          });
      }
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
        return;
      }
      setError(caught);
      setPhase("error");
    }
  }, []);

  useEffect(() => {
    void loadLists();
  }, [loadLists]);

  useEffect(() => {
    if (selectedId) {
      void loadTasks(selectedId, showCompleted);
    }
  }, [selectedId, showCompleted, loadTasks]);

  const selectedList = lists.find((list) => list.id === selectedId) ?? null;

  const refresh = () => {
    if (selectedId) {
      void loadTasks(selectedId, showCompleted, true);
    } else {
      void loadLists(true);
    }
  };

  const runAction = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);

    try {
      await action();
      if (selectedId) {
        await loadTasks(selectedId, showCompleted, true);
      }
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "needs_reauth") {
        setPhase("disconnected");
      } else {
        setError(caught);
      }
    } finally {
      setBusy(false);
    }
  };

  const saveDraft = async () => {
    if (!draft || !selectedId) return;

    if (!draft.title.trim()) {
      setError(new DesktopError("task_title_required"));
      return;
    }

    await runAction(async () => {
      await createTask({
        listId: selectedId,
        title: draft.title,
        notes: draft.notes.trim() || undefined,
        due: draft.due || undefined,
      });
      setDraft(null);
    });
  };

  const saveEditing = async () => {
    if (!editing) return;

    if (!editing.title.trim()) {
      setError(new DesktopError("task_title_required"));
      return;
    }

    await runAction(async () => {
      await updateTask({
        listId: editing.listId,
        taskId: editing.id,
        title: editing.title,
        notes: editing.notes ?? "",
        due: editing.due ? editing.due.slice(0, 10) : "",
      });
      setEditing(null);
    });
  };

  const openCount =
    phase === "ready" ? tasks.filter((task) => task.status !== "completed").length : null;

  return (
    <>
      {phase === "disconnected" ? (
        <Panel flush>
          <EmptyState
            icon={<TasksIcon size={22} />}
            title={t("tasks.disconnected.title")}
            text={t("tasks.disconnected.text")}
            action={
              <a className="btn btn--primary" href={hrefForView("settings")}>
                {t("common.toSettings")}
              </a>
            }
          />
        </Panel>
      ) : (
        <div className="tasks-layout">
          <Panel flush className="list-rail">
            <div className="rail-head">
              <span className="panel__title">{t("tasks.lists")}</span>
              <button
                className="btn btn--ghost btn--icon"
                type="button"
                onClick={() => void loadLists(true)}
                disabled={busy}
                aria-label={t("tasks.reloadListsLabel")}
                title={t("tasks.reloadLists")}
              >
                <RefreshIcon size={16} />
              </button>
            </div>

            <ul className="list-nav">
              {lists.length === 0 && phase !== "loading" ? (
                <li className="list-nav__empty">
                  {phase === "error" ? t("tasks.listsLoadFailed") : t("tasks.noLists")}
                </li>
              ) : null}
              {lists.map((list) => (
                <li key={list.id}>
                  <button
                    type="button"
                    className={
                      list.id === selectedId ? "list-item list-item--active" : "list-item"
                    }
                    aria-pressed={list.id === selectedId}
                    onClick={() => {
                      setEditing(null);
                      setDraft(null);
                      setSelectedId(list.id);
                    }}
                  >
                    <span className="list-item__mark" aria-hidden="true" />
                    <span className="list-item__name" title={list.title || t("common.untitled")}>
                      {list.title || t("common.untitled")}
                    </span>
                  </button>
                </li>
              ))}
            </ul>

            <div className="rail-foot">
              <TasksIcon size={14} />
              <span>{t("tasks.railFoot")}</span>
            </div>
          </Panel>

          <Panel flush className="tasks-main">
            <div className="tasks-toolbar">
              <div className="tasks-toolbar__title">
                <h2 className="tasks-heading" title={selectedList?.title ?? t("tasks.title")}>
                  {selectedList?.title ?? t("tasks.title")}
                </h2>
                {openCount !== null && !showCompleted ? (
                  <span className="tasks-count">
                    {t("tasks.openCount", {
                      count: openCount,
                      formattedCount: formatNumber(openCount),
                    })}
                  </span>
                ) : null}
              </div>

              <div className="tasks-toolbar__controls">
                <div className="segmented" role="group" aria-label={t("tasks.filter")}>
                  <button
                    type="button"
                    className={showCompleted ? "segment" : "segment segment--active"}
                    aria-pressed={!showCompleted}
                    onClick={() => setShowCompleted(false)}
                  >
                    {t("tasks.open")}
                  </button>
                  <button
                    type="button"
                    className={showCompleted ? "segment segment--active" : "segment"}
                    aria-pressed={showCompleted}
                    onClick={() => setShowCompleted(true)}
                  >
                    {t("tasks.withCompleted")}
                  </button>
                </div>
                <button
                  className="btn btn--primary btn--sm"
                  type="button"
                  onClick={() => {
                    setEditing(null);
                    setDraft({ ...EMPTY_DRAFT });
                  }}
                  disabled={busy || !selectedId}
                >
                  <PlusIcon size={16} />
                  {t("tasks.newTask")}
                </button>
              </div>
            </div>

            {error ? (
              <div className="error-banner" role="alert">
                <span>{errorText(error, t)}</span>
                <button
                  className="btn btn--secondary btn--sm"
                  type="button"
                  onClick={() => {
                    setError(null);
                    refresh();
                  }}
                >
                  {t("common.retry")}
                </button>
              </div>
            ) : null}

            {draft ? (
              <div className="composer">
                <div className="composer__head">
                  <p className="composer__title">{t("tasks.newTask")}</p>
                  <button
                    className="btn btn--ghost btn--icon"
                    type="button"
                    onClick={() => setDraft(null)}
                    aria-label={t("tasks.discardNewLabel")}
                    title={t("tasks.discard")}
                  >
                    <TrashIcon size={15} />
                  </button>
                </div>
                <div className="composer__fields">
                  <label className="field field--grow">
                    <span className="field__label">{t("tasks.fields.title")}</span>
                    <input
                      className="input"
                      value={draft.title}
                      maxLength={1024}
                      onChange={(event) =>
                        setDraft({ ...draft, title: event.target.value })
                      }
                      autoFocus
                      placeholder={t("tasks.fields.titlePlaceholder")}
                    />
                  </label>
                  <label className="field field--date">
                    <span className="field__label">{t("tasks.fields.due")}</span>
                    <input
                      className="input"
                      type="date"
                      value={draft.due}
                      onChange={(event) => setDraft({ ...draft, due: event.target.value })}
                    />
                  </label>
                </div>
                <label className="field">
                  <span className="field__label">{t("tasks.fields.notes")}</span>
                  <textarea
                    className="input input--area"
                    value={draft.notes}
                    rows={2}
                    maxLength={8192}
                    onChange={(event) =>
                      setDraft({ ...draft, notes: event.target.value })
                    }
                    placeholder={t("tasks.fields.notesPlaceholder")}
                  />
                </label>
                <div className="composer__actions">
                  <button
                    className="btn btn--ghost btn--sm"
                    type="button"
                    onClick={() => setDraft(null)}
                    disabled={busy}
                  >
                    {t("common.cancel")}
                  </button>
                  <button
                    className="btn btn--primary btn--sm"
                    type="button"
                    onClick={() => void saveDraft()}
                    disabled={busy}
                  >
                    {t("tasks.saveTask")}
                  </button>
                </div>
              </div>
            ) : null}

            {phase === "loading" ? (
              <div
                className="skeleton-list"
                aria-busy="true"
                aria-label={t("tasks.loadingLabel")}
              >
                {[0, 1, 2, 3].map((row) => (
                  <div className="skeleton-row" key={row}>
                    <span className="skeleton skeleton--check" />
                    <span className="skeleton-row__text">
                      <span className="skeleton skeleton--title" />
                      <span className="skeleton skeleton--short" />
                    </span>
                  </div>
                ))}
              </div>
            ) : tasks.length === 0 ? (
              phase === "error" ? null : (
                <EmptyState
                  icon={<TasksIcon size={22} />}
                  title={
                    showCompleted ? t("tasks.empty.all.title") : t("tasks.empty.open.title")
                  }
                  text={
                    showCompleted ? t("tasks.empty.all.text") : t("tasks.empty.open.text")
                  }
                  action={
                    <button
                      className="btn btn--secondary btn--sm"
                      type="button"
                      onClick={() => setDraft({ ...EMPTY_DRAFT })}
                      disabled={!selectedId}
                    >
                      <PlusIcon size={15} />
                      {t("tasks.addTask")}
                    </button>
                  }
                />
              )
            ) : (
              <ul className="task-list">
                {tasks.map((task) => {
                  const isEditing = editing?.id === task.id;
                  const completed = task.status === "completed";
                  const due = formatDue(task.due);
                  const overdue = isOverdue(task);
                  const title = task.title || t("common.untitled");

                  if (isEditing) {
                    return (
                      <li className="task-row task-row--editing" key={task.id}>
                        <div className="composer composer--inline">
                          <div className="composer__fields">
                            <label className="field field--grow">
                              <span className="field__label">{t("tasks.fields.title")}</span>
                              <input
                                className="input"
                                value={editing.title}
                                maxLength={1024}
                                onChange={(event) =>
                                  setEditing({ ...editing, title: event.target.value })
                                }
                                autoFocus
                              />
                            </label>
                            <label className="field field--date">
                              <span className="field__label">{t("tasks.fields.due")}</span>
                              <input
                                className="input"
                                type="date"
                                value={editing.due ? editing.due.slice(0, 10) : ""}
                                onChange={(event) =>
                                  setEditing({ ...editing, due: event.target.value })
                                }
                              />
                            </label>
                          </div>
                          <label className="field">
                            <span className="field__label">{t("tasks.fields.notes")}</span>
                            <textarea
                              className="input input--area"
                              value={editing.notes ?? ""}
                              rows={2}
                              maxLength={8192}
                              onChange={(event) =>
                                setEditing({ ...editing, notes: event.target.value })
                              }
                            />
                          </label>
                          <div className="composer__actions">
                            <button
                              className="btn btn--ghost btn--sm"
                              type="button"
                              onClick={() => setEditing(null)}
                              disabled={busy}
                            >
                              {t("common.cancel")}
                            </button>
                            <button
                              className="btn btn--primary btn--sm"
                              type="button"
                              onClick={() => void saveEditing()}
                              disabled={busy}
                            >
                              {t("tasks.saveChanges")}
                            </button>
                          </div>
                        </div>
                      </li>
                    );
                  }

                  return (
                    <li
                      className={completed ? "task-row task-row--done" : "task-row"}
                      key={task.id}
                    >
                      <button
                        type="button"
                        role="checkbox"
                        aria-checked={completed}
                        aria-label={
                          completed
                            ? t("tasks.aria.reopen", { title })
                            : t("tasks.aria.complete", { title })
                        }
                        className="task-check"
                        disabled={busy}
                        onClick={() =>
                          void runAction(() =>
                            setTaskCompleted({
                              listId: task.listId,
                              taskId: task.id,
                              completed: !completed,
                            }),
                          )
                        }
                      >
                        {completed ? <CheckIcon size={13} /> : null}
                      </button>

                      <div className="task-main">
                        <p className="task-title">{title}</p>
                        {task.notes ? <TaskNotes text={task.notes} /> : null}
                        <div className="task-meta">
                          {due ? (
                            <span className={overdue ? "due due--late" : "due"}>
                              <CalendarIcon size={12} />
                              {overdue
                                ? t("tasks.overdue", { date: due })
                                : t("tasks.due", { date: due })}
                            </span>
                          ) : (
                            <span className="task-meta__muted">{t("tasks.noDue")}</span>
                          )}
                          {completed ? (
                            <span className="task-meta__done">
                              <CheckIcon size={12} />
                              {t("tasks.done")}
                            </span>
                          ) : null}
                        </div>
                      </div>

                      <div className="task-actions">
                        <button
                          type="button"
                          className="btn btn--ghost btn--icon"
                          title={t("tasks.edit")}
                          aria-label={t("tasks.aria.edit", { title })}
                          onClick={() => {
                            setDraft(null);
                            setEditing({ ...task });
                          }}
                          disabled={busy}
                        >
                          <PencilIcon size={15} />
                        </button>
                        <button
                          type="button"
                          className="btn btn--ghost btn--icon btn--icon-danger"
                          title={t("tasks.delete")}
                          aria-label={t("tasks.aria.delete", { title })}
                          onClick={() => setPendingDelete(task)}
                          disabled={busy}
                        >
                          <TrashIcon size={15} />
                        </button>
                      </div>
                    </li>
                  );
                })}
              </ul>
            )}
          </Panel>
        </div>
      )}

      <Dialog
        open={pendingDelete !== null}
        title={t("tasks.deleteDialog.title")}
        text={
          pendingDelete
            ? t("tasks.deleteDialog.text", {
                title: pendingDelete.title || t("common.untitled"),
                list: selectedList?.title ?? t("tasks.deleteDialog.defaultList"),
              })
            : undefined
        }
        onClose={() => setPendingDelete(null)}
        actions={
          <>
            <button
              className="btn btn--ghost"
              type="button"
              onClick={() => setPendingDelete(null)}
              disabled={busy}
              data-autofocus
            >
              {t("common.cancel")}
            </button>
            <button
              className="btn btn--danger"
              type="button"
              disabled={busy}
              onClick={() => {
                const task = pendingDelete;
                if (!task) return;
                setPendingDelete(null);
                void runAction(() => deleteTask(task.listId, task.id));
              }}
            >
              <TrashIcon size={15} />
              {t("tasks.delete")}
            </button>
          </>
        }
      />
    </>
  );
}
