import { useCallback, useEffect, useRef, useState, type UIEvent } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import { GoogleIcon } from "../components/GoogleIcon";
import {
  AlertIcon,
  ArrowRightIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  FolderIcon,
  InboxIcon,
  MailIcon,
  MoreIcon,
  PencilIcon,
  RefreshIcon,
  SearchIcon,
  TrashIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import { currentLocale } from "../i18n";
import {
  batchModifyMail,
  batchTrashMail,
  batchUntrashMail,
  DesktopError,
  getMail,
  getMailAttachment,
  isDesktop,
  listMail,
  modifyMail,
  prefetchMailDetails,
  sendMail,
  trashMail,
  untrashMail,
  type GmailDetail,
  type MailMessage,
} from "../lib/desktop";
import { downloadBase64 } from "../lib/download";
import { errorText } from "../lib/errors";
import { formatBytes } from "../lib/format";
import { hrefForView } from "../lib/navigation";
import { useConnection } from "../lib/useConnection";
import { useMobileLayout } from "../lib/useMobile";

type FolderKey = "inbox" | "all" | "sent" | "drafts" | "archive" | "spam" | "trash";
type Phase = "loading" | "ready" | "error" | "disconnected";
type ComposerMode = "compose" | "reply" | "replyAll" | "forward";

const FOLDERS: { key: FolderKey; icon: typeof InboxIcon }[] = [
  { key: "inbox", icon: InboxIcon },
  { key: "sent", icon: ArrowRightIcon },
  { key: "drafts", icon: PencilIcon },
  { key: "archive", icon: FolderIcon },
  { key: "spam", icon: AlertIcon },
  { key: "trash", icon: TrashIcon },
  { key: "all", icon: MailIcon },
];

interface ComposerState {
  mode: ComposerMode;
  to: string;
  cc: string;
  subject: string;
  body: string;
  threadId: string | null;
  inReplyTo: string | null;
  references: string | null;
}

interface DetailAction {
  key: string;
  label: string;
  variant: "secondary" | "ghost";
  mobilePrimary?: boolean;
  onClick: () => void;
}

function formatMailDate(value: string, locale: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  const today = new Date();
  const sameDay =
    date.getFullYear() === today.getFullYear() &&
    date.getMonth() === today.getMonth() &&
    date.getDate() === today.getDate();
  return new Intl.DateTimeFormat(
    locale,
    sameDay
      ? { hour: "2-digit", minute: "2-digit" }
      : { day: "2-digit", month: "2-digit", year: "numeric" },
  ).format(date);
}

function formatMailDateFull(value: string, locale: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return value;
  return new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(date);
}

function senderName(message: MailMessage): string {
  return message.from || message.fromEmail || "";
}

function replySubject(subject: string): string {
  return /^\s*(re|aw|antw|rép|rif)\s*:/i.test(subject) ? subject : `Re: ${subject}`;
}

function forwardSubject(subject: string): string {
  return /^\s*(fwd?|wg|tr|rv)\s*:/i.test(subject) ? subject : `Fwd: ${subject}`;
}

function splitAddresses(value: string): string[] {
  return value
    .split(/[;,]/)
    .map((entry) => entry.trim())
    .filter(Boolean);
}

function bareEmail(value: string): string {
  const match = /<([^>]+)>/.exec(value);
  return (match ? match[1] : value).trim();
}

function replyAllRecipients(detail: GmailDetail, ownEmail: string | null): string[] {
  const seen = new Set<string>([bareEmail(detail.fromEmail || detail.from).toLowerCase()]);
  if (ownEmail) seen.add(ownEmail.trim().toLowerCase());
  const recipients: string[] = [];
  for (const address of [...splitAddresses(detail.to), ...splitAddresses(detail.cc)]) {
    const email = bareEmail(address).toLowerCase();
    if (!email || seen.has(email)) continue;
    seen.add(email);
    recipients.push(address);
  }
  return recipients;
}

export function MailPage() {
  const { t } = useTranslation();
  const locale = currentLocale();
  const mobile = useMobileLayout();
  const desktop = isDesktop();
  const { status, ready } = useConnection();
  const connected = status?.connected ?? false;

  const [folder, setFolder] = useState<FolderKey>("inbox");
  const [unreadOnly, setUnreadOnly] = useState(false);
  const [query, setQuery] = useState("");
  const [searchAll, setSearchAll] = useState(false);
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [messages, setMessages] = useState<MailMessage[]>([]);
  const [nextToken, setNextToken] = useState<string | null>(null);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  const [actionBusy, setActionBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [foldersOpen, setFoldersOpen] = useState(false);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());
  const [bulkBusy, setBulkBusy] = useState(false);
  const [bulkError, setBulkError] = useState<unknown | null>(null);
  const selectAllRef = useRef<HTMLInputElement>(null);

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<GmailDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<unknown | null>(null);

  const [composer, setComposer] = useState<ComposerState | null>(null);
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState<unknown | null>(null);
  const [actionsOpen, setActionsOpen] = useState(false);
  const loadSeq = useRef(0);
  const actionMenuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(query.trim()), 350);
    return () => window.clearTimeout(timer);
  }, [query]);

  useEffect(() => {
    if (!actionsOpen) return;
    const onPointer = (event: MouseEvent) => {
      if (actionMenuRef.current && !actionMenuRef.current.contains(event.target as Node)) {
        setActionsOpen(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setActionsOpen(false);
    };
    document.addEventListener("mousedown", onPointer);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onPointer);
      document.removeEventListener("keydown", onKey);
    };
  }, [actionsOpen]);

  useEffect(() => {
    if (!ready) return;
    if (!desktop || !connected) {
      setPhase("disconnected");
      setMessages([]);
    }
  }, [ready, desktop, connected]);

  const loadMessages = useCallback(
    async (reset: boolean, pageToken?: string | null, refresh = false) => {
      if (!desktop || !connected) return;
      const seq = ++loadSeq.current;
      if (reset) {
        setPhase("loading");
        setError(null);
        setNextToken(null);
        setBulkError(null);
        if (pageToken == null) setSelectedIds(new Set());
        if (refresh) setMessages([]);
      } else {
        setLoadingMore(true);
      }

      const request = {
        folder: searchAll && debouncedQuery ? "all" : folder,
        unreadOnly,
        query: debouncedQuery,
        pageToken: pageToken ?? null,
      };

      try {
        const result = await listMail({ ...request, refresh });
        if (seq !== loadSeq.current) return;
        setMessages((current) =>
          reset ? result.data.messages : [...current, ...result.data.messages],
        );
        setNextToken(result.data.nextPageToken);
        setPhase("ready");

        if (reset && pageToken == null) {
          prefetchMailDetails(result.data.messages.slice(0, 12).map((entry) => entry.id));
        }
        // Alte lokale Daten sofort zeigen und im Hintergrund frisch holen.
        if (reset && pageToken == null && !refresh && result.fromCache && result.stale) {
          void listMail({ ...request, refresh: true })
            .then((fresh) => {
              if (seq !== loadSeq.current) return;
              setMessages(fresh.data.messages);
              setNextToken(fresh.data.nextPageToken);
              prefetchMailDetails(fresh.data.messages.slice(0, 12).map((entry) => entry.id));
            })
            .catch(() => {
              // Lokale Daten bleiben stehen, wenn die Aktualisierung scheitert.
            });
        }
      } catch (caught) {
        if (seq !== loadSeq.current) return;
        const failure = caught as DesktopError;
        if (failure.code === "not_connected" || failure.code === "needs_reauth") {
          setPhase("disconnected");
        } else {
          setError(caught);
          setPhase("error");
        }
      } finally {
        if (seq === loadSeq.current) setLoadingMore(false);
      }
    },
    [desktop, connected, folder, unreadOnly, debouncedQuery, searchAll],
  );

  useEffect(() => {
    if (!ready || !connected || !desktop) return;
    void loadMessages(true);
  }, [ready, connected, desktop, loadMessages]);

  const closeDetail = () => {
    setSelectedId(null);
    setDetail(null);
    setDetailError(null);
    setActionBusy(false);
    setActionsOpen(false);
  };

  const selectFolder = (next: FolderKey) => {
    setFoldersOpen(false);
    if (next === folder) return;
    closeDetail();
    setSearchAll(false);
    setFolder(next);
  };

  const openMessage = useCallback(
    async (id: string) => {
      setSelectedId(id);
      setDetail(null);
      setDetailError(null);
      setActionsOpen(false);
      setDetailLoading(true);

      const applyDetail = (loaded: GmailDetail) => {
        setDetail(loaded);
        if (loaded.unread) {
          void modifyMail(loaded.id, [], ["UNREAD"])
            .then(() => {
              setDetail((current) =>
                current && current.id === loaded.id ? { ...current, unread: false } : current,
              );
              setMessages((current) =>
                current.map((item) =>
                  item.id === loaded.id ? { ...item, unread: false } : item,
                ),
              );
            })
            .catch(() => {
              // Das Lesen bleibt möglich, auch wenn das Markieren fehlschlägt.
            });
        }
      };

      try {
        const result = await getMail(id, false);
        setDetailLoading(false);
        applyDetail(result.data);
        // Veralteter lokaler Inhalt: sofort anzeigen, dann still nachladen.
        if (result.fromCache && result.stale) {
          void getMail(id, true)
            .then((fresh) => {
              setDetail((current) =>
                current && current.id === fresh.data.id ? fresh.data : current,
              );
            })
            .catch(() => {
              // Der lokale Inhalt bleibt stehen.
            });
        }
      } catch (caught) {
        setDetailLoading(false);
        const failure = caught as DesktopError;
        if (failure.code === "not_connected" || failure.code === "needs_reauth") {
          setPhase("disconnected");
        } else {
          setDetailError(caught);
        }
      }
    },
    [],
  );

  const runAction = async (action: () => Promise<unknown>, closeAfter = false) => {
    setActionBusy(true);
    setDetailError(null);
    try {
      await action();
      if (closeAfter) closeDetail();
      await loadMessages(true);
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
      } else {
        setDetailError(caught);
      }
    } finally {
      setActionBusy(false);
    }
  };

  const toggleRead = async () => {
    if (!detail) return;
    await runAction(() =>
      modifyMail(detail.id, detail.unread ? [] : ["UNREAD"], detail.unread ? ["UNREAD"] : []),
    );
    setDetail((current) => (current ? { ...current, unread: !current.unread } : current));
    setMessages((current) =>
      current.map((item) =>
        item.id === detail.id ? { ...item, unread: !detail.unread } : item,
      ),
    );
  };

  const toggleSelect = (id: string) => {
    setSelectedIds((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleSelectAll = () => {
    setSelectedIds((current) => {
      const allSelected =
        messages.length > 0 && messages.every((message) => current.has(message.id));
      if (allSelected) return new Set();
      return new Set(messages.map((message) => message.id));
    });
  };

  const runBulk = async (action: (ids: string[]) => Promise<unknown>) => {
    const ids = messages
      .filter((message) => selectedIds.has(message.id))
      .map((message) => message.id);
    if (ids.length === 0) return;
    setBulkBusy(true);
    setBulkError(null);
    setNotice(null);
    try {
      await action(ids);
      setSelectedIds(new Set());
      setNotice(t("mail.bulk.done"));
      window.setTimeout(() => setNotice(null), 4000);
      await loadMessages(true, null, true);
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setPhase("disconnected");
      } else {
        setBulkError(caught);
      }
    } finally {
      setBulkBusy(false);
    }
  };

  const openComposer = (mode: ComposerMode) => {
    setSendError(null);
    if (mode === "compose" || !detail) {
      setComposer({
        mode: "compose",
        to: "",
        cc: "",
        subject: "",
        body: "",
        threadId: null,
        inReplyTo: null,
        references: null,
      });
      return;
    }
    if (mode === "reply" || mode === "replyAll") {
      const cc =
        mode === "replyAll"
          ? replyAllRecipients(detail, status?.accountEmail ?? null).join(", ")
          : "";
      setComposer({
        mode,
        to: detail.fromEmail || detail.from,
        cc,
        subject: replySubject(detail.subject),
        body: `\n\n${detail.bodyText
          .split("\n")
          .map((line) => `> ${line}`)
          .join("\n")}`,
        threadId: detail.threadId || null,
        inReplyTo: detail.messageIdHeader || null,
        references: detail.messageIdHeader || null,
      });
      return;
    }
    setComposer({
      mode: "forward",
      to: "",
      cc: "",
      subject: forwardSubject(detail.subject),
      body: `\n\n---------- ${t("mail.forwardTitle")} ----------\n${t("mail.fields.from")}: ${detail.from}\n${t("mail.fields.date")}: ${formatMailDateFull(detail.date, locale)}\n${t("mail.fields.subject")}: ${detail.subject}\n${t("mail.fields.to")}: ${detail.to}\n\n${detail.bodyText}`,
      threadId: null,
      inReplyTo: null,
      references: null,
    });
  };

  const submitComposer = async () => {
    if (!composer) return;
    setSending(true);
    setSendError(null);
    try {
      await sendMail({
        to: composer.to,
        cc: composer.cc,
        subject: composer.subject,
        body: composer.body,
        threadId: composer.threadId,
        inReplyTo: composer.inReplyTo,
        references: composer.references,
      });
      setComposer(null);
      setNotice(t("mail.sent"));
      window.setTimeout(() => setNotice(null), 4000);
      await loadMessages(true);
    } catch (caught) {
      setSendError(caught);
    } finally {
      setSending(false);
    }
  };

  const downloadAttachment = async (attachmentId: string, filename: string, mimeType: string) => {
    if (!detail) return;
    try {
      const data = await getMailAttachment(detail.id, attachmentId);
      await downloadBase64(data, filename, mimeType);
    } catch (caught) {
      setDetailError(caught);
    }
  };

  const folderLabel = (key: FolderKey) =>
    key === "inbox" ? t("mail.folders.inbox") : t(`mail.folders.${key}`);
  const detailOpen = selectedId !== null;

  const handleListScroll = (event: UIEvent<HTMLDivElement>) => {
    const node = event.currentTarget;
    if (
      nextToken &&
      !loadingMore &&
      phase === "ready" &&
      node.scrollTop + node.clientHeight >= node.scrollHeight - 80
    ) {
      void loadMessages(false, nextToken);
    }
  };

  const detailDate = detail ? formatMailDateFull(detail.date, locale) : "";

  const buildDetailActions = (mail: GmailDetail): DetailAction[] => {
    const actions: DetailAction[] = [];
    if (folder !== "trash") {
      actions.push({
        key: "reply",
        label: t("mail.actions.reply"),
        variant: "secondary",
        mobilePrimary: true,
        onClick: () => openComposer("reply"),
      });
      if (replyAllRecipients(mail, status?.accountEmail ?? null).length > 0) {
        actions.push({
          key: "replyAll",
          label: t("mail.actions.replyAll"),
          variant: "secondary",
          onClick: () => openComposer("replyAll"),
        });
      }
      actions.push({
        key: "forward",
        label: t("mail.actions.forward"),
        variant: "secondary",
        mobilePrimary: true,
        onClick: () => openComposer("forward"),
      });
    }
    actions.push({
      key: "read",
      label: mail.unread ? t("mail.actions.markRead") : t("mail.actions.markUnread"),
      variant: "ghost",
      onClick: () => void toggleRead(),
    });
    if (folder === "trash") {
      actions.push({
        key: "restore",
        label: t("mail.actions.restore"),
        variant: "ghost",
        onClick: () => void runAction(() => untrashMail(mail.id), true),
      });
    } else if (folder === "spam") {
      actions.push({
        key: "notSpam",
        label: t("mail.actions.notSpam"),
        variant: "ghost",
        onClick: () => void runAction(() => modifyMail(mail.id, ["INBOX"], ["SPAM"]), true),
      });
      actions.push({
        key: "trash",
        label: t("mail.actions.trash"),
        variant: "ghost",
        onClick: () => void runAction(() => trashMail(mail.id), true),
      });
    } else {
      if (folder === "archive") {
        actions.push({
          key: "moveInbox",
          label: t("mail.actions.moveInbox"),
          variant: "ghost",
          onClick: () => void runAction(() => modifyMail(mail.id, ["INBOX"], []), true),
        });
      } else if (folder === "inbox" || folder === "all") {
        actions.push({
          key: "archive",
          label: t("mail.actions.archive"),
          variant: "ghost",
          onClick: () => void runAction(() => modifyMail(mail.id, [], ["INBOX"]), true),
        });
      }
      actions.push({
        key: "spam",
        label: t("mail.actions.spam"),
        variant: "ghost",
        onClick: () => void runAction(() => modifyMail(mail.id, ["SPAM"], ["INBOX"]), true),
      });
      actions.push({
        key: "trash",
        label: t("mail.actions.trash"),
        variant: "ghost",
        onClick: () => void runAction(() => trashMail(mail.id), true),
      });
    }
    return actions;
  };

  const detailActions = detail ? buildDetailActions(detail) : [];
  const menuActions = detailActions.filter((action) => !action.mobilePrimary);
  const visibleActions = mobile
    ? detailActions.filter((action) => action.mobilePrimary)
    : detailActions;

  const selectedCount = selectedIds.size;
  const allSelected =
    messages.length > 0 && messages.every((message) => selectedIds.has(message.id));
  const someSelected = selectedCount > 0 && !allSelected;

  useEffect(() => {
    if (selectAllRef.current) selectAllRef.current.indeterminate = someSelected;
  }, [someSelected]);

  const bulkActions: { key: string; label: string; onClick: (ids: string[]) => Promise<unknown> }[] = [];
  if (folder === "trash") {
    bulkActions.push({
      key: "restore",
      label: t("mail.actions.restore"),
      onClick: (ids) => batchUntrashMail(ids),
    });
  } else {
    bulkActions.push({
      key: "read",
      label: t("mail.actions.markRead"),
      onClick: (ids) => batchModifyMail(ids, [], ["UNREAD"]),
    });
    bulkActions.push({
      key: "unread",
      label: t("mail.actions.markUnread"),
      onClick: (ids) => batchModifyMail(ids, ["UNREAD"], []),
    });
  }
  if (folder === "spam") {
    bulkActions.push({
      key: "notSpam",
      label: t("mail.actions.notSpam"),
      onClick: (ids) => batchModifyMail(ids, ["INBOX"], ["SPAM"]),
    });
  }
  if (folder === "inbox" || folder === "all") {
    bulkActions.push({
      key: "archive",
      label: t("mail.actions.archive"),
      onClick: (ids) => batchModifyMail(ids, [], ["INBOX"]),
    });
  }
  if (folder === "archive") {
    bulkActions.push({
      key: "moveInbox",
      label: t("mail.actions.moveInbox"),
      onClick: (ids) => batchModifyMail(ids, ["INBOX"], []),
    });
  }
  if (folder !== "spam" && folder !== "trash") {
    bulkActions.push({
      key: "spam",
      label: t("mail.actions.spam"),
      onClick: (ids) => batchModifyMail(ids, ["SPAM"], ["INBOX"]),
    });
  }
  if (folder !== "trash") {
    bulkActions.push({
      key: "trash",
      label: t("mail.actions.trash"),
      onClick: (ids) => batchTrashMail(ids),
    });
  }

  return (
    <>
      <div className={mobile && detailOpen ? "mail-layout mail-layout--detail" : "mail-layout"}>
        <Panel flush className="mail-folders">
          <div className="mail-folders__head">
            <span className="panel__title">{t("mail.foldersTitle")}</span>
          </div>
          <button
            type="button"
            className="folder-toggle"
            aria-expanded={foldersOpen}
            aria-controls="mail-folder-list"
            aria-label={t("mail.foldersToggle", { folder: folderLabel(folder) })}
            onClick={() => setFoldersOpen((open) => !open)}
          >
            <FolderIcon size={16} />
            <span className="folder-toggle__label">{folderLabel(folder)}</span>
            <ChevronRightIcon size={16} className="folder-toggle__chevron" />
          </button>
          <ul
            id="mail-folder-list"
            className={foldersOpen ? "folder-list folder-list--open" : "folder-list"}
          >
            {FOLDERS.map((entry) => {
              const Icon = entry.icon;
              const active = entry.key === folder;
              return (
                <li key={entry.key}>
                  <button
                    type="button"
                    className={active ? "folder folder--active" : "folder"}
                    aria-current={active ? "true" : undefined}
                    onClick={() => selectFolder(entry.key)}
                  >
                    <Icon size={16} />
                    <span>{folderLabel(entry.key)}</span>
                  </button>
                </li>
              );
            })}
          </ul>
        </Panel>

        <Panel flush className="mail-list">
          <div className="mail-toolbar">
            <label className="search mail-search">
              <SearchIcon size={16} />
              <input
                className="search__input"
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder={t("mail.search")}
                aria-label={t("mail.search")}
              />
            </label>
            {query.trim() ? (
              <div className="segmented mail-scope" role="group" aria-label={t("mail.searchScope")}>
                <button
                  className={!searchAll ? "segment segment--active" : "segment"}
                  type="button"
                  aria-pressed={!searchAll}
                  onClick={() => setSearchAll(false)}
                >
                  {t("mail.searchInFolder")}
                </button>
                <button
                  className={searchAll ? "segment segment--active" : "segment"}
                  type="button"
                  aria-pressed={searchAll}
                  onClick={() => setSearchAll(true)}
                >
                  {t("mail.searchEverywhere")}
                </button>
              </div>
            ) : null}
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={() => openComposer("compose")}
              disabled={phase === "disconnected"}
            >
              <PencilIcon size={15} />
              {t("mail.compose")}
            </button>
            <div className="segmented" role="group" aria-label={t("mail.filter")}>
              <button
                className={!unreadOnly ? "segment segment--active" : "segment"}
                type="button"
                aria-pressed={!unreadOnly}
                onClick={() => {
                  closeDetail();
                  setUnreadOnly(false);
                }}
              >
                {t("mail.all")}
              </button>
              <button
                className={unreadOnly ? "segment segment--active" : "segment"}
                type="button"
                aria-pressed={unreadOnly}
                onClick={() => {
                  closeDetail();
                  setUnreadOnly(true);
                }}
              >
                {t("mail.unread")}
              </button>
            </div>
            <button
              className="btn btn--ghost btn--icon"
              type="button"
              onClick={() => void loadMessages(true, null, true)}
              disabled={phase === "loading" || !connected}
              aria-label={t("common.refresh")}
              title={t("common.refresh")}
            >
              <RefreshIcon size={16} />
            </button>
          </div>

          {notice ? (
            <p className="mail-notice" role="status">
              {notice}
            </p>
          ) : null}

          {phase === "ready" && messages.length > 0 ? (
            <div className="mail-bulk" role="group" aria-label={t("mail.bulk.actions")}>
              <div className="mail-bulk__row">
                <label className="mail-bulk__all">
                  <input
                    ref={selectAllRef}
                    type="checkbox"
                    className="mail-check"
                    checked={allSelected}
                    onChange={toggleSelectAll}
                    disabled={bulkBusy}
                  />
                  <span>{t("mail.bulk.selectAll")}</span>
                </label>
                {selectedCount > 0 ? (
                  <span className="mail-bulk__count">
                    {t("mail.bulk.selected", { count: selectedCount })}
                  </span>
                ) : null}
                {selectedCount > 0 ? (
                  <button
                    type="button"
                    className="btn btn--ghost btn--sm"
                    onClick={() => setSelectedIds(new Set())}
                    disabled={bulkBusy}
                  >
                    {t("mail.bulk.clear")}
                  </button>
                ) : null}
              </div>
              {selectedCount > 0 ? (
                <div className="mail-bulk__actions">
                  {bulkActions.map((action) => (
                    <button
                      key={action.key}
                      type="button"
                      className="btn btn--secondary btn--sm"
                      disabled={bulkBusy}
                      onClick={() => void runBulk(action.onClick)}
                    >
                      {action.label}
                    </button>
                  ))}
                </div>
              ) : null}
              {bulkError ? (
                <p className="mail-bulk__error" role="alert">
                  {errorText(bulkError, t, "mail.bulk.failed")}
                </p>
              ) : null}
            </div>
          ) : null}

          {phase === "disconnected" ? (
            <EmptyState
              icon={<MailIcon size={24} />}
              title={t("common.disconnected")}
              text={t("mail.disconnected")}
              action={
                <a className="btn btn--primary" href={hrefForView("settings")}>
                  {t("common.toSettings")}
                </a>
              }
            />
          ) : phase === "error" ? (
            <div className="banner banner--danger banner--inline" role="alert">
              <span className="banner__icon">
                <AlertIcon size={16} />
              </span>
              <div className="banner__main">
                <p className="banner__text">{errorText(error, t, "mail.loadFailed")}</p>
                <button
                  className="btn btn--secondary btn--sm"
                  type="button"
                  onClick={() => void loadMessages(true, null, true)}
                >
                  {t("common.retry")}
                </button>
              </div>
            </div>
          ) : phase === "loading" && messages.length === 0 ? (
            <div className="skeleton-list" aria-busy="true" aria-label={t("mail.loadingLabel")}>
              {[0, 1, 2, 3].map((row) => (
                <div className="skeleton-row" key={row}>
                  <span className="skeleton-row__text">
                    <span className="skeleton skeleton--title" />
                    <span className="skeleton skeleton--short" />
                  </span>
                </div>
              ))}
            </div>
          ) : messages.length === 0 ? (
            <EmptyState
              icon={<GoogleIcon service="mail" size={24} />}
              title={t("mail.empty.title")}
              text={debouncedQuery ? t("mail.empty.search") : t("mail.empty.text")}
            />
          ) : (
            <div className="mail-list-scroll" onScroll={handleListScroll}>
              <ul className="mail-rows">
                {messages.map((message) => {
                  const active = selectedId === message.id;
                  const selected = selectedIds.has(message.id);
                  return (
                    <li
                      className={selected ? "mail-item mail-item--selected" : "mail-item"}
                      key={message.id}
                    >
                      <input
                        type="checkbox"
                        className="mail-check"
                        checked={selected}
                        onChange={() => toggleSelect(message.id)}
                        disabled={bulkBusy}
                        aria-label={t("mail.bulk.selectOne", {
                          subject: message.subject || t("mail.noSubject"),
                        })}
                      />
                      <button
                        type="button"
                        className={active ? "mail-row mail-row--active" : "mail-row"}
                        onClick={() => void openMessage(message.id)}
                      >
                        <span className="mail-row__top">
                          <span className="mail-row__from">
                            {message.unread ? (
                              <span className="mail-row__dot" aria-hidden="true" />
                            ) : null}
                            {senderName(message)}
                          </span>
                          <span className="mail-row__time">
                            {formatMailDate(message.date, locale)}
                          </span>
                        </span>
                        <span
                          className={
                            message.unread ? "mail-row__subject mail-row__subject--unread" : "mail-row__subject"
                          }
                        >
                          {message.subject || t("mail.noSubject")}
                        </span>
                        <span className="mail-row__snippet">{message.snippet}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
              {loadingMore ? (
                <p className="mail-loading-more" role="status">
                  {t("common.loading")}
                </p>
              ) : null}
              {nextToken && !loadingMore ? (
                <div className="mail-load-more">
                  <button
                    className="btn btn--secondary btn--sm"
                    type="button"
                    onClick={() => void loadMessages(false, nextToken)}
                  >
                    {t("mail.loadMore")}
                  </button>
                </div>
              ) : null}
            </div>
          )}
        </Panel>

        <Panel flush className="mail-reader">
          {detailOpen ? (
            <div className="mail-reader-scroll">
              <button type="button" className="mail-back btn btn--ghost btn--sm" onClick={closeDetail}>
                <ChevronLeftIcon size={16} />
                <span>{t("mail.back")}</span>
              </button>

              {detailLoading ? (
                <div className="skeleton-list" aria-busy="true" aria-label={t("common.loading")}>
                  <div className="skeleton skeleton--title" />
                  <div className="skeleton skeleton--short" />
                  <div className="skeleton" />
                </div>
              ) : detailError ? (
                <div className="banner banner--danger banner--inline" role="alert">
                  <span className="banner__icon">
                    <AlertIcon size={16} />
                  </span>
                  <div className="banner__main">
                    <p className="banner__text">
                      {errorText(detailError, t, "mail.detailLoadFailed")}
                    </p>
                    <button
                      className="btn btn--secondary btn--sm"
                      type="button"
                      onClick={() => {
                        if (selectedId) void openMessage(selectedId);
                      }}
                    >
                      {t("common.retry")}
                    </button>
                  </div>
                </div>
              ) : detail ? (
                <>
                  <header className="mail-reader__head">
                    <h2 className="mail-reader__subject">
                      {detail.subject || t("mail.noSubject")}
                    </h2>
                    <dl className="mail-meta">
                      <dt>{t("mail.fields.from")}</dt>
                      <dd>{detail.from}</dd>
                      {detail.to ? (
                        <>
                          <dt>{t("mail.fields.to")}</dt>
                          <dd>{detail.to}</dd>
                        </>
                      ) : null}
                      {detail.cc ? (
                        <>
                          <dt>{t("mail.fields.cc")}</dt>
                          <dd>{detail.cc}</dd>
                        </>
                      ) : null}
                      <dt>{t("mail.fields.date")}</dt>
                      <dd>{detailDate}</dd>
                    </dl>
                    <div className="mail-actions" ref={actionMenuRef}>
                      {visibleActions.map((action) => (
                        <button
                          key={action.key}
                          className={`btn btn--${action.variant} btn--sm`}
                          type="button"
                          onClick={action.onClick}
                          disabled={actionBusy}
                        >
                          {action.label}
                        </button>
                      ))}
                      {mobile && menuActions.length > 0 ? (
                        <button
                          className="btn btn--ghost btn--sm mail-actions__more"
                          type="button"
                          aria-haspopup="menu"
                          aria-expanded={actionsOpen}
                          onClick={() => setActionsOpen((value) => !value)}
                          disabled={actionBusy}
                        >
                          <MoreIcon size={16} />
                          {t("mail.actionsMenu")}
                        </button>
                      ) : null}
                      {mobile && actionsOpen && menuActions.length > 0 ? (
                        <div
                          className="mail-action-menu"
                          role="menu"
                          aria-label={t("mail.actionsMenu")}
                        >
                          {menuActions.map((action) => (
                            <button
                              key={action.key}
                              className="mail-action-menu__item"
                              type="button"
                              role="menuitem"
                              onClick={() => {
                                setActionsOpen(false);
                                action.onClick();
                              }}
                              disabled={actionBusy}
                            >
                              {action.label}
                            </button>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  </header>
                  <div className="mail-body">{detail.bodyText}</div>
                  {detail.attachments.length > 0 ? (
                    <section className="mail-attachments">
                      <h3 className="mail-attachments__title">{t("mail.attachments")}</h3>
                      <ul className="mail-attachment-list">
                        {detail.attachments.map((attachment) => (
                          <li className="mail-attachment" key={attachment.id}>
                            <span className="mail-attachment__name">{attachment.filename}</span>
                            <span className="mail-attachment__size">
                              {formatBytes(String(attachment.size))}
                            </span>
                            <button
                              className="btn btn--secondary btn--sm"
                              type="button"
                              onClick={() =>
                                void downloadAttachment(
                                  attachment.id,
                                  attachment.filename,
                                  attachment.mimeType,
                                )
                              }
                            >
                              {t("mail.download")}
                            </button>
                          </li>
                        ))}
                      </ul>
                    </section>
                  ) : null}
                </>
              ) : null}
            </div>
          ) : (
            <div className="reader-placeholder">
              <MailIcon size={24} />
              <p className="empty__title">{t("mail.reader.title")}</p>
              <p className="empty__text">{t("mail.reader.text")}</p>
            </div>
          )}
        </Panel>
      </div>

      <Dialog
        open={composer !== null}
        title={
          composer?.mode === "reply" || composer?.mode === "replyAll"
            ? t("mail.replyTitle")
            : composer?.mode === "forward"
              ? t("mail.forwardTitle")
              : t("mail.composeTitle")
        }
        onClose={() => {
          if (!sending) setComposer(null);
        }}
        actions={
          <>
            <button
              className="btn btn--ghost"
              type="button"
              onClick={() => setComposer(null)}
              disabled={sending}
            >
              {t("common.cancel")}
            </button>
            <button
              className="btn btn--primary"
              type="button"
              onClick={() => void submitComposer()}
              disabled={sending}
              data-autofocus
            >
              {sending ? t("mail.sending") : t("mail.send")}
            </button>
          </>
        }
      >
        {composer ? (
          <div className="mail-composer">
            <label className="field">
              <span className="field__label">{t("mail.fields.to")}</span>
              <input
                className="input"
                type="email"
                multiple
                value={composer.to}
                onChange={(event) => setComposer({ ...composer, to: event.target.value })}
                autoFocus
              />
            </label>
            <label className="field">
              <span className="field__label">{t("mail.fields.cc")}</span>
              <input
                className="input"
                type="email"
                multiple
                value={composer.cc}
                onChange={(event) => setComposer({ ...composer, cc: event.target.value })}
              />
            </label>
            <label className="field">
              <span className="field__label">{t("mail.fields.subject")}</span>
              <input
                className="input"
                value={composer.subject}
                onChange={(event) => setComposer({ ...composer, subject: event.target.value })}
              />
            </label>
            <label className="field">
              <span className="field__label">{t("mail.fields.body")}</span>
              <textarea
                className="input input--area mail-composer__body"
                value={composer.body}
                rows={10}
                onChange={(event) => setComposer({ ...composer, body: event.target.value })}
              />
            </label>
            {sendError ? (
              <p className="setting__note" role="alert">
                {errorText(sendError, t, "mail.sendFailed")}
              </p>
            ) : null}
          </div>
        ) : null}
      </Dialog>
    </>
  );
}

