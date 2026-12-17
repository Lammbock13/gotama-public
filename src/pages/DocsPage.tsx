import { useCallback, useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import { GoogleIcon } from "../components/GoogleIcon";
import {
  AlertIcon,
  ChevronLeftIcon,
  PencilIcon,
  PlusIcon,
  RefreshIcon,
  SearchIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import {
  createDoc,
  DesktopError,
  getDoc,
  isDesktop,
  listDocs,
  updateDoc,
  type DocsBlock,
  type DocsDocument,
  type DocsRun,
  type DriveFile,
} from "../lib/desktop";
import { errorText } from "../lib/errors";
import { formatBytes, formatMediumDate, formatNumber } from "../lib/format";
import { consumeDocId, hrefForView } from "../lib/navigation";
import { useConnection } from "../lib/useConnection";

type Phase = "loading" | "ready" | "error" | "disconnected";

const DOCS_MIME = "application/vnd.google-apps.document";

function Runs({ runs, fallback }: { runs?: DocsRun[]; fallback?: string }) {
  const items = runs && runs.length > 0 ? runs : fallback ? [{ text: fallback }] : [];
  return (
    <>
      {items.map((run, index) => {
        let node: ReactNode = run.text;
        if (run.strike) node = <s>{node}</s>;
        if (run.underline) node = <u>{node}</u>;
        if (run.italic) node = <em>{node}</em>;
        if (run.bold) node = <strong>{node}</strong>;
        return <span key={index}>{node}</span>;
      })}
    </>
  );
}

function DocumentBlocks({ blocks, text }: { blocks?: DocsBlock[]; text: string }) {
  if (!blocks || blocks.length === 0) {
    return text.trim() ? <pre className="docs-content">{text}</pre> : <></>;
  }

  const out: ReactNode[] = [];
  let index = 0;
  while (index < blocks.length) {
    const block = blocks[index];

    if (block.kind === "listItem") {
      const ordered = block.ordered === true;
      const start = index;
      const items: DocsBlock[] = [];
      while (
        index < blocks.length &&
        blocks[index].kind === "listItem" &&
        (blocks[index].ordered === true) === ordered
      ) {
        items.push(blocks[index]);
        index += 1;
      }
      const ListTag = ordered ? "ol" : "ul";
      out.push(
        <ListTag
          key={`list-${start}`}
          className={
            ordered ? "docs-items docs-items--ordered" : "docs-items docs-items--bullet"
          }
        >
          {items.map((item, itemIndex) => (
            <li
              key={`item-${start}-${itemIndex}`}
              className="docs-item"
              style={
                {
                  "--docs-depth": Math.min(4, Math.max(0, item.level ?? 0)),
                } as CSSProperties
              }
            >
              <Runs runs={item.runs} fallback={item.text} />
            </li>
          ))}
        </ListTag>,
      );
      continue;
    }

    if (block.kind === "table") {
      const rows = block.rows ?? [];
      out.push(
        <div className="docs-table-wrap" key={`table-${index}`}>
          <table className="docs-table">
            <tbody>
              {rows.map((row, rowIndex) => (
                <tr key={rowIndex}>
                  {row.map((cell, cellIndex) =>
                    rowIndex === 0 ? (
                      <th key={cellIndex} scope="col">
                        {cell}
                      </th>
                    ) : (
                      <td key={cellIndex}>{cell}</td>
                    ),
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
      index += 1;
      continue;
    }

    if (block.kind === "heading") {
      const level = Math.min(3, Math.max(1, block.level ?? 1));
      const Tag = level === 1 ? "h2" : level === 2 ? "h3" : "h4";
      out.push(
        <Tag key={`block-${index}`} className={`docs-h docs-h--${level}`}>
          <Runs runs={block.runs} fallback={block.text} />
        </Tag>,
      );
    } else if (block.kind === "title") {
      out.push(
        <h2 key={`block-${index}`} className="docs-h docs-h--title">
          <Runs runs={block.runs} fallback={block.text} />
        </h2>,
      );
    } else if (block.kind === "subtitle") {
      out.push(
        <p key={`block-${index}`} className="docs-subtitle">
          <Runs runs={block.runs} fallback={block.text} />
        </p>,
      );
    } else {
      out.push(
        <p key={`block-${index}`} className="docs-paragraph">
          <Runs runs={block.runs} fallback={block.text} />
        </p>,
      );
    }
    index += 1;
  }

  return <div className="docs-page">{out}</div>;
}

export function DocsPage() {
  const { t } = useTranslation();
  const desktop = isDesktop();
  const { status, ready } = useConnection();
  const connected = status?.connected ?? false;

  const [docs, setDocs] = useState<DriveFile[]>([]);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const [query, setQuery] = useState("");

  const [selectedId, setSelectedId] = useState<string | null>(() => consumeDocId());
  const [document, setDocument] = useState<DocsDocument | null>(null);
  const [docLoading, setDocLoading] = useState(false);
  const [docError, setDocError] = useState<unknown | null>(null);
  const [editing, setEditing] = useState(false);
  const [editText, setEditText] = useState("");
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<unknown | null>(null);

  const [createOpen, setCreateOpen] = useState(false);
  const [createTitle, setCreateTitle] = useState("");
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<unknown | null>(null);

  useEffect(() => {
    if (!ready) return;
    if (!desktop || !connected) {
      setPhase("disconnected");
      setDocs([]);
    }
  }, [ready, desktop, connected]);

  const loadDocs = useCallback(async () => {
    if (!desktop || !connected) return;
    setPhase("loading");
    setError(null);
    try {
      setDocs(await listDocs());
      setPhase("ready");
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
    void loadDocs();
  }, [ready, connected, desktop, reloadKey, loadDocs]);

  const loadDocument = useCallback(async (id: string) => {
    setDocLoading(true);
    setDocError(null);
    setDocument(null);
    try {
      const loaded = await getDoc(id);
      setDocument(loaded);
      setEditText(loaded.text);
    } catch (caught) {
      const failure = caught as DesktopError;
      if (failure.code === "not_connected" || failure.code === "needs_reauth") {
        setSelectedId(null);
        setPhase("disconnected");
      } else {
        setDocError(caught);
      }
    } finally {
      setDocLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!selectedId || !ready || !connected || !desktop) return;
    void loadDocument(selectedId);
  }, [selectedId, ready, connected, desktop, loadDocument]);

  const openDoc = (id: string) => {
    setEditing(false);
    setSaveError(null);
    setSelectedId(id);
  };

  const closeDoc = () => {
    setSelectedId(null);
    setDocument(null);
    setDocError(null);
    setEditing(false);
    setSaveError(null);
  };

  const saveDocument = async () => {
    if (!document || !selectedId) return;
    setSaving(true);
    setSaveError(null);
    try {
      const updated = await updateDoc(selectedId, editText);
      setDocument(updated);
      setEditText(updated.text);
      setEditing(false);
    } catch (caught) {
      setSaveError(caught);
    } finally {
      setSaving(false);
    }
  };

  const openCreate = () => {
    setCreateTitle("");
    setCreateError(null);
    setCreateOpen(true);
  };

  const closeCreate = useCallback(() => {
    if (creating) return;
    setCreateOpen(false);
    setCreateError(null);
  }, [creating]);

  const submitCreate = async () => {
    const title = createTitle.trim();
    if (!title || creating) return;
    setCreating(true);
    setCreateError(null);
    try {
      const created = await createDoc(title);
      setCreateOpen(false);
      setQuery("");
      setDocs((current) => [
        {
          id: created.documentId,
          name: created.title || title,
          mimeType: DOCS_MIME,
          modified: new Date().toISOString(),
          size: null,
          parents: ["root"],
        },
        ...current.filter((entry) => entry.id !== created.documentId),
      ]);
      setSaveError(null);
      setDocument(created);
      setEditText(created.text);
      setEditing(true);
      setDocError(null);
      setSelectedId(created.documentId);
    } catch (caught) {
      setCreateError(caught);
    } finally {
      setCreating(false);
    }
  };

  if (selectedId) {
    const hasContent = Boolean(
      document &&
        (document.text.trim().length > 0 ||
          (document.blocks && document.blocks.length > 0)),
    );

    return (
      <div className="docs-view">
        <div className="page-toolbar docs-doc-toolbar">
          <button className="btn btn--secondary btn--sm" type="button" onClick={closeDoc}>
            <ChevronLeftIcon size={15} />
            {t("common.back")}
          </button>
          {document && !editing && document.editable ? (
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={() => {
                setEditText(document.text);
                setSaveError(null);
                setEditing(true);
              }}
            >
              <PencilIcon size={15} />
              {t("docs.edit")}
            </button>
          ) : null}
        </div>

        {docError ? (
          <div className="banner banner--danger" role="alert">
            <span className="banner__icon">
              <AlertIcon size={18} />
            </span>
            <div className="banner__main">
              <p className="banner__text">{errorText(docError, t, "docs.loadFailed")}</p>
              <button
                className="btn btn--secondary btn--sm"
                type="button"
                onClick={() => selectedId && void loadDocument(selectedId)}
              >
                {t("common.retry")}
              </button>
            </div>
          </div>
        ) : docLoading || !document ? (
          <div className="skeleton-list" aria-busy="true" aria-label={t("docs.loadingLabel")}>
            <div className="skeleton skeleton--title" />
            <div className="skeleton" />
            <div className="skeleton" />
          </div>
        ) : (
          <Panel
            title={document.title || t("docs.unnamed")}
            hint={document.editable ? t("docs.editableHint") : t("docs.readOnlyHint")}
          >
            {editing ? (
              <div className="docs-editor">
                <p className="setting__note">{t("docs.editNote")}</p>
                <textarea
                  className="input input--area docs-editor__area"
                  value={editText}
                  onChange={(event) => setEditText(event.target.value)}
                  rows={18}
                  autoFocus
                  aria-label={document.title || t("docs.unnamed")}
                />
                {saveError ? (
                  <p className="setting__note" role="alert">
                    {errorText(saveError, t, "docs.saveFailed")}
                  </p>
                ) : null}
                <div className="composer__actions docs-editor__actions">
                  <button
                    className="btn btn--ghost btn--sm"
                    type="button"
                    onClick={() => {
                      setEditText(document.text);
                      setSaveError(null);
                      setEditing(false);
                    }}
                    disabled={saving}
                  >
                    {t("common.cancel")}
                  </button>
                  <button
                    className="btn btn--primary btn--sm"
                    type="button"
                    onClick={() => void saveDocument()}
                    disabled={saving}
                  >
                    {saving ? t("docs.saving") : t("docs.save")}
                  </button>
                </div>
              </div>
            ) : (
              <>
                {!document.editable ? (
                  <p className="setting__note docs-note">{t("docs.complex")}</p>
                ) : null}
                {hasContent ? (
                  <DocumentBlocks blocks={document.blocks} text={document.text} />
                ) : (
                  <EmptyState
                    icon={<GoogleIcon service="docs" size={24} />}
                    title={t("docs.emptyDocument.title")}
                    text={t("docs.emptyDocument.text")}
                  />
                )}
              </>
            )}
          </Panel>
        )}
      </div>
    );
  }

  const normalizedQuery = query.trim().toLowerCase();
  const filteredDocs = normalizedQuery
    ? docs.filter((file) => (file.name || t("docs.unnamed")).toLowerCase().includes(normalizedQuery))
    : docs;
  const documentCount = filteredDocs.length;

  return (
    <div className="docs-view">
      {connected ? (
        <div className="docs-toolbar">
          <label className="search docs-search">
            <SearchIcon size={16} />
            <input
              className="search__input"
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={t("docs.search")}
              aria-label={t("docs.search")}
            />
          </label>
          <div className="docs-toolbar__actions">
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={openCreate}
            >
              <PlusIcon size={15} />
              {t("docs.newDocument")}
            </button>
            <button
              className="btn btn--secondary btn--sm"
              type="button"
              onClick={() => setReloadKey((value) => value + 1)}
              disabled={phase === "loading"}
            >
              <RefreshIcon size={15} />
              {phase === "loading" ? t("common.loading") : t("common.refresh")}
            </button>
          </div>
        </div>
      ) : null}

      {error ? (
        <div className="banner banner--danger" role="alert">
          <span className="banner__icon">
            <AlertIcon size={18} />
          </span>
          <div className="banner__main">
            <p className="banner__text">{errorText(error, t, "docs.loadFailed")}</p>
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

      {!desktop ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("common.desktopOnlyTitle")}
            text={t("docs.browserOnly")}
          />
        </Panel>
      ) : phase === "disconnected" ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("common.disconnected")}
            text={t("docs.disconnected")}
            action={
              <a className="btn btn--primary" href={hrefForView("settings")}>
                {t("common.toSettings")}
              </a>
            }
          />
        </Panel>
      ) : phase === "loading" && docs.length === 0 ? (
        <div className="skeleton-list" aria-busy="true" aria-label={t("docs.loadingLabel")}>
          <div className="skeleton" />
          <div className="skeleton" />
          <div className="skeleton" />
        </div>
      ) : phase === "error" && docs.length === 0 ? null : docs.length === 0 ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("docs.empty.title")}
            text={t("docs.empty.text")}
            action={
              <a className="btn btn--secondary btn--sm" href={hrefForView("drive")}>
                {t("docs.toDrive")}
              </a>
            }
          />
        </Panel>
      ) : filteredDocs.length === 0 ? (
        <Panel flush>
          <EmptyState
            icon={<GoogleIcon service="docs" size={26} />}
            title={t("docs.noResults.title")}
            text={t("docs.noResults.text")}
            action={
              <button
                className="btn btn--secondary btn--sm"
                type="button"
                onClick={() => setQuery("")}
              >
                {t("docs.clearSearch")}
              </button>
            }
          />
        </Panel>
      ) : (
        <Panel
          title={t("docs.documents")}
          hint={t("docs.count", {
            count: documentCount,
            formattedCount: formatNumber(documentCount),
          })}
          flush
        >
          <ul className="docs-list">
            {filteredDocs.map((file) => (
              <li key={file.id}>
                <button
                  type="button"
                  className="docs-row docs-row--button"
                  onClick={() => openDoc(file.id)}
                >
                  <span className="docs-row__icon">
                    <GoogleIcon service="docs" size={22} />
                  </span>
                  <span className="docs-row__main">
                    <span className="docs-row__name">{file.name || t("docs.unnamed")}</span>
                    <span className="docs-row__meta">
                      {t("docs.documents")}
                      {file.modified
                        ? ` · ${t("common.modified", {
                            date: formatMediumDate(file.modified),
                          })}`
                        : ""}
                    </span>
                  </span>
                  <span className="docs-row__size">{formatBytes(file.size)}</span>
                </button>
              </li>
            ))}
          </ul>
        </Panel>
      )}

      <Dialog
        open={createOpen}
        title={t("docs.newDocumentTitle")}
        onClose={closeCreate}
        actions={
          <>
            <button
              className="btn btn--ghost btn--sm"
              type="button"
              onClick={closeCreate}
              disabled={creating}
            >
              {t("common.cancel")}
            </button>
            <button
              className="btn btn--primary btn--sm"
              type="button"
              onClick={() => void submitCreate()}
              disabled={creating || createTitle.trim().length === 0}
            >
              {creating ? t("docs.creating") : t("docs.create")}
            </button>
          </>
        }
      >
        <div className="field">
          <label className="field__label" htmlFor="docs-new-title">
            {t("docs.titleLabel")}
          </label>
          <input
            id="docs-new-title"
            className="input"
            type="text"
            value={createTitle}
            maxLength={200}
            onChange={(event) => setCreateTitle(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void submitCreate();
              }
            }}
            placeholder={t("docs.titlePlaceholder")}
            data-autofocus
          />
          {createError ? (
            <p className="setting__note" role="alert">
              {errorText(createError, t, "docs.createFailed")}
            </p>
          ) : null}
        </div>
      </Dialog>
    </div>
  );
}
