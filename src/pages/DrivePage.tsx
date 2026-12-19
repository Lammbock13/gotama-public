import { useCallback, useEffect, useMemo, useRef, useState, type UIEvent } from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../components/Dialog";
import { EmptyState } from "../components/EmptyState";
import { GoogleIcon } from "../components/GoogleIcon";
import {
  AlertIcon,
  ChevronLeftIcon,
  ChevronRightIcon,
  CloseIcon,
  FolderIcon,
  GridIcon,
  ListIcon,
  MaximizeIcon,
  RefreshIcon,
  SearchIcon,
} from "../components/Icons";
import { Panel } from "../components/Panel";
import {
  DesktopError,
  downloadDriveFile,
  isDesktop,
  listDrive,
  previewDriveFile,
  type DriveFile,
  type DrivePreview,
} from "../lib/desktop";
import { downloadBase64 } from "../lib/download";
import { errorText } from "../lib/errors";
import { formatBytes, formatMediumDate } from "../lib/format";
import { hrefForView, rememberDocId } from "../lib/navigation";
import { useConnection } from "../lib/useConnection";

type Phase = "loading" | "ready" | "error" | "disconnected";
type ViewMode = "list" | "grid";

const FOLDER_MIME = "application/vnd.google-apps.folder";
const DOCS_MIME = "application/vnd.google-apps.document";

interface FolderCrumb {
  id: string;
  name: string;
}

function imageDataUrl(mimeType: string, dataBase64: string): string {
  const mime = /^image\/[a-z0-9.+-]+$/i.test(mimeType) ? mimeType : "image/png";
  return `data:${mime};base64,${dataBase64}`;
}

export function DrivePage() {
  const { t } = useTranslation();
  const desktop = isDesktop();
  const { status, ready } = useConnection();
  const connected = status?.connected ?? false;

  const [stack, setStack] = useState<FolderCrumb[]>([]);
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [viewMode, setViewMode] = useState<ViewMode>("list");
  const [files, setFiles] = useState<DriveFile[]>([]);
  const [nextToken, setNextToken] = useState<string | null>(null);
  const [phase, setPhase] = useState<Phase>("loading");
  const [error, setError] = useState<unknown | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);

  const [previewFile, setPreviewFile] = useState<DriveFile | null>(null);
  const [preview, setPreview] = useState<DrivePreview | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<unknown | null>(null);
  const [downloading, setDownloading] = useState(false);
  const [downloadError, setDownloadError] = useState<unknown | null>(null);
  const [downloadNotice, setDownloadNotice] = useState<string | null>(null);
  const [zoom, setZoom] = useState(1);
  const [fullscreen, setFullscreen] = useState(false);
  const [pageIndex, setPageIndex] = useState(0);

  const seq = useRef(0);
  const currentFolderId = stack.length > 0 ? stack[stack.length - 1].id : "root";

  useEffect(() => {
    const timer = window.setTimeout(() => setDebouncedQuery(query.trim()), 350);
    return () => window.clearTimeout(timer);
  }, [query]);

  useEffect(() => {
    if (!ready) return;
    if (!desktop || !connected) {
      setPhase("disconnected");
      setFiles([]);
    }
  }, [ready, desktop, connected]);

  const loadFiles = useCallback(
    async (reset: boolean, pageToken?: string | null, refresh = false) => {
      if (!desktop || !connected) return;
      const requestSeq = ++seq.current;
      if (reset) {
        setPhase("loading");
        setError(null);
        setNextToken(null);
        if (refresh) setFiles([]);
      } else {
        setLoadingMore(true);
      }

      const request = {
        folderId: debouncedQuery ? null : currentFolderId,
        query: debouncedQuery || null,
        pageToken: pageToken ?? null,
      };

      try {
        const result = await listDrive({ ...request, refresh });
        if (requestSeq !== seq.current) return;
        setFiles((current) =>
          reset ? result.data.files : [...current, ...result.data.files],
        );
        setNextToken(result.data.nextPageToken);
        setPhase("ready");
        if (reset && pageToken == null && !refresh && result.fromCache && result.stale) {
          void listDrive({ ...request, refresh: true })
            .then((fresh) => {
              if (requestSeq !== seq.current) return;
              setFiles(fresh.data.files);
              setNextToken(fresh.data.nextPageToken);
            })
            .catch(() => {
              // Lokale Dateiliste bleibt stehen.
            });
        }
      } catch (caught) {
        if (requestSeq !== seq.current) return;
        const failure = caught as DesktopError;
        if (failure.code === "not_connected" || failure.code === "needs_reauth") {
          setPhase("disconnected");
        } else {
          setError(caught);
          setPhase("error");
        }
      } finally {
        if (requestSeq === seq.current) setLoadingMore(false);
      }
    },
    [desktop, connected, currentFolderId, debouncedQuery],
  );

  useEffect(() => {
    if (!ready || !connected || !desktop) return;
    void loadFiles(true);
  }, [ready, connected, desktop, loadFiles]);

  const openFolder = (folder: DriveFile) => {
    setQuery("");
    setDebouncedQuery("");
    setStack((current) => [...current, { id: folder.id, name: folder.name || t("common.untitled") }]);
  };

  const goToCrumb = (index: number) => {
    setQuery("");
    setDebouncedQuery("");
    setStack((current) => (index < 0 ? [] : current.slice(0, index + 1)));
  };

  const fileKind = useMemo(() => {
    return (mimeType: string) => {
      if (mimeType === DOCS_MIME) return t("search.fileKind.docs");
      if (mimeType === "application/vnd.google-apps.spreadsheet") return t("search.fileKind.sheets");
      if (mimeType === "application/vnd.google-apps.presentation") return t("search.fileKind.slides");
      if (mimeType === FOLDER_MIME) return t("search.fileKind.folder");
      return t("search.fileKind.file");
    };
  }, [t]);

  const openFile = (file: DriveFile) => {
    if (file.mimeType === FOLDER_MIME) {
      openFolder(file);
      return;
    }
    setPreviewFile(file);
    setPreview(null);
    setPreviewError(null);
    setDownloadError(null);
    setDownloadNotice(null);
    setZoom(1);
    setFullscreen(false);
    setPageIndex(0);
  };

  useEffect(() => {
    if (!previewFile) return;
    let active = true;
    setPreviewLoading(true);
    setPreviewError(null);
    setPreview(null);
    setZoom(1);
    setFullscreen(false);
    setPageIndex(0);
    void previewDriveFile(previewFile.id)
      .then((result) => {
        if (active) setPreview(result);
      })
      .catch((caught) => {
        if (active) setPreviewError(caught);
      })
      .finally(() => {
        if (active) setPreviewLoading(false);
      });
    return () => {
      active = false;
    };
  }, [previewFile]);

  useEffect(() => {
    if (!fullscreen) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        event.preventDefault();
        setFullscreen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [fullscreen]);

  const downloadSelected = async () => {
    if (!previewFile) return;
    setDownloading(true);
    setDownloadError(null);
    setDownloadNotice(null);
    try {
      const result = await downloadDriveFile(previewFile.id);
      const saved = await downloadBase64(result.dataBase64, result.filename, result.mimeType);
      if (saved) setDownloadNotice(t("drive.downloadSaved", { path: saved.location }));
    } catch (caught) {
      setDownloadError(caught);
    } finally {
      setDownloading(false);
    }
  };

  const openInDocs = () => {
    if (!previewFile) return;
    rememberDocId(previewFile.id);
    setPreviewFile(null);
    window.location.hash = hrefForView("docs");
  };

  const handleScroll = (event: UIEvent<HTMLDivElement>) => {
    const node = event.currentTarget;
    if (
      nextToken &&
      !loadingMore &&
      phase === "ready" &&
      node.scrollTop + node.clientHeight >= node.scrollHeight - 80
    ) {
      void loadFiles(false, nextToken);
    }
  };

  const iconFor = (file: DriveFile, size = 18) => {
    if (file.mimeType === FOLDER_MIME) return <FolderIcon size={size} />;
    if (file.mimeType === DOCS_MIME) return <GoogleIcon service="docs" size={size} />;
    return <GoogleIcon service="drive" size={size} />;
  };

  const pdfPages = preview?.kind === "pdf" ? (preview.pages ?? []) : [];
  const safePageIndex = pdfPages.length > 0 ? Math.min(pageIndex, pdfPages.length - 1) : 0;
  const viewerSrc =
    preview?.kind === "image" && preview.dataBase64
      ? imageDataUrl(preview.mimeType, preview.dataBase64)
      : preview?.kind === "pdf" && pdfPages.length > 0
        ? `data:image/jpeg;base64,${pdfPages[safePageIndex]}`
        : null;
  const stepZoom = (delta: number) =>
    setZoom((current) => Math.min(4, Math.max(0.5, Math.round((current + delta) * 100) / 100)));
  const viewerControls = (allowFullscreen: boolean) =>
    viewerSrc ? (
    <div className="drive-viewer-controls">
      <button
        className="btn btn--ghost btn--icon btn--sm"
        type="button"
        onClick={() => stepZoom(-0.25)}
        disabled={zoom <= 0.5}
        aria-label={t("drive.preview.zoomOut")}
        title={t("drive.preview.zoomOut")}
      >
        −
      </button>
      <span className="drive-viewer-zoom" aria-live="polite">
        {Math.round(zoom * 100)}%
      </span>
      <button
        className="btn btn--ghost btn--icon btn--sm"
        type="button"
        onClick={() => stepZoom(0.25)}
        disabled={zoom >= 4}
        aria-label={t("drive.preview.zoomIn")}
        title={t("drive.preview.zoomIn")}
      >
        +
      </button>
      <button
        className="btn btn--ghost btn--sm"
        type="button"
        onClick={() => setZoom(1)}
        disabled={zoom === 1}
      >
        {t("drive.preview.zoomReset")}
      </button>
      {allowFullscreen ? (
        <button
          className="btn btn--ghost btn--sm"
          type="button"
          onClick={() => setFullscreen(true)}
        >
          <MaximizeIcon size={15} />
          {t("drive.preview.fullscreen")}
        </button>
      ) : null}
    </div>
  ) : null;
  const pageNav = preview?.kind === "pdf" && pdfPages.length > 0 ? (
    <div className="drive-page-nav">
      <button
        className="btn btn--ghost btn--icon btn--sm"
        type="button"
        onClick={() => setPageIndex(Math.max(0, safePageIndex - 1))}
        disabled={safePageIndex <= 0}
        aria-label={t("drive.preview.previousPage")}
        title={t("drive.preview.previousPage")}
      >
        <ChevronLeftIcon size={16} />
      </button>
      <span className="drive-page-indicator">
        {t("drive.preview.page", { current: safePageIndex + 1, total: pdfPages.length })}
      </span>
      <button
        className="btn btn--ghost btn--icon btn--sm"
        type="button"
        onClick={() => setPageIndex(Math.min(pdfPages.length - 1, safePageIndex + 1))}
        disabled={safePageIndex >= pdfPages.length - 1}
        aria-label={t("drive.preview.nextPage")}
        title={t("drive.preview.nextPage")}
      >
        <ChevronRightIcon size={16} />
      </button>
    </div>
  ) : null;
  const viewerImage = viewerSrc ? (
    <img
      className="drive-preview-image"
      src={viewerSrc}
      alt={previewFile?.name || t("drive.preview.title")}
      style={{ width: `${Math.round(zoom * 100)}%` }}
      draggable={false}
    />
  ) : null;

  return (
    <>
      <div className="drive-layout">
        <Panel flush className="drive-rail">
          <div className="drive-rail__head">
            <span className="panel__title">{t("drive.myStorage")}</span>
          </div>
          <ul className="folder-list">
            <li>
              <button
                type="button"
                className={
                  debouncedQuery === "" && stack.length === 0
                    ? "folder folder--active"
                    : "folder"
                }
                onClick={() => goToCrumb(-1)}
              >
                <GoogleIcon service="drive" size={18} />
                <span>{t("drive.title")}</span>
              </button>
            </li>
            <li>
              <a className="folder" href={hrefForView("docs")}>
                <GoogleIcon service="docs" size={18} />
                <span>{t("drive.googleDocs")}</span>
              </a>
            </li>
          </ul>
          <div className="drive-rail__note">
            <FolderIcon size={15} />
            <span>{t("drive.eyebrow")}</span>
          </div>
        </Panel>

        <Panel flush className="drive-main">
          <div className="mail-toolbar">
            <label className="search drive-search">
              <SearchIcon size={16} />
              <input
                className="search__input"
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder={t("drive.search")}
                aria-label={t("drive.search")}
              />
            </label>
            <div className="segmented" role="group" aria-label={t("drive.view")}>
              <button
                className={viewMode === "list" ? "segment segment--active" : "segment"}
                type="button"
                aria-pressed={viewMode === "list"}
                onClick={() => setViewMode("list")}
              >
                <ListIcon size={15} />
                {t("drive.list")}
              </button>
              <button
                className={viewMode === "grid" ? "segment segment--active" : "segment"}
                type="button"
                aria-pressed={viewMode === "grid"}
                onClick={() => setViewMode("grid")}
              >
                <GridIcon size={15} />
                {t("drive.grid")}
              </button>
            </div>
            <button
              className="btn btn--ghost btn--icon"
              type="button"
              onClick={() => void loadFiles(true, null, true)}
              disabled={!connected || phase === "loading"}
              aria-label={t("common.refresh")}
              title={t("common.refresh")}
            >
              <RefreshIcon size={16} />
            </button>
          </div>

          {debouncedQuery === "" ? (
            <nav className="drive-crumbs" aria-label={t("drive.breadcrumb")}>
              <button
                type="button"
                className="drive-crumb"
                onClick={() => goToCrumb(-1)}
                disabled={stack.length === 0}
              >
                {t("drive.myStorage")}
              </button>
              {stack.map((crumb, index) => (
                <span className="drive-crumb-wrap" key={crumb.id}>
                  <ChevronRightIcon size={13} aria-hidden="true" />
                  <button
                    type="button"
                    className="drive-crumb"
                    onClick={() => goToCrumb(index)}
                    disabled={index === stack.length - 1}
                  >
                    {crumb.name}
                  </button>
                </span>
              ))}
            </nav>
          ) : null}

          {phase === "disconnected" ? (
            <EmptyState
              icon={<GoogleIcon service="drive" size={24} />}
              title={t("common.disconnected")}
              text={t("drive.disconnected")}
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
                <p className="banner__text">{errorText(error, t, "drive.loadFailed")}</p>
                <button
                  className="btn btn--secondary btn--sm"
                  type="button"
                  onClick={() => void loadFiles(true, null, true)}
                >
                  {t("common.retry")}
                </button>
              </div>
            </div>
          ) : phase === "loading" && files.length === 0 ? (
            <div className="skeleton-list" aria-busy="true" aria-label={t("drive.loadingLabel")}>
              {[0, 1, 2, 3].map((row) => (
                <div className="skeleton-row" key={row}>
                  <span className="skeleton-row__text">
                    <span className="skeleton skeleton--title" />
                    <span className="skeleton skeleton--short" />
                  </span>
                </div>
              ))}
            </div>
          ) : files.length === 0 ? (
            <EmptyState
              icon={<GoogleIcon service="drive" size={24} />}
              title={
                debouncedQuery ? t("drive.noResults.title") : t("drive.empty.title")
              }
              text={
                debouncedQuery ? t("drive.noResults.text") : t("drive.empty.text")
              }
            />
          ) : (
            <div className="drive-scroll" onScroll={handleScroll}>
              {viewMode === "list" ? (
                <div className="file-table">
                  <div className="file-head">
                    <span>{t("drive.columns.name")}</span>
                    <span>{t("drive.columns.modified")}</span>
                    <span>{t("drive.columns.size")}</span>
                  </div>
                  <ul className="drive-file-list">
                    {files.map((file) => (
                      <li key={file.id}>
                        <button
                          type="button"
                          className="drive-file-row"
                          onClick={() => openFile(file)}
                        >
                          <span className="drive-file-row__name">
                            <span className="demo-file-row__icon">{iconFor(file)}</span>
                            <span className="drive-file-row__label">
                              {file.name || t("common.untitled")}
                            </span>
                          </span>
                          <span className="drive-file-row__modified">
                            {formatMediumDate(file.modified)}
                          </span>
                          <span className="drive-file-row__size">{formatBytes(file.size)}</span>
                        </button>
                      </li>
                    ))}
                  </ul>
                </div>
              ) : (
                <ul className="drive-grid">
                  {files.map((file) => (
                    <li key={file.id}>
                      <button
                        type="button"
                        className="drive-card"
                        onClick={() => openFile(file)}
                      >
                        <span className="drive-card__icon">{iconFor(file, 24)}</span>
                        <span className="drive-card__name">{file.name || t("common.untitled")}</span>
                        <span className="drive-card__meta">
                          {[fileKind(file.mimeType), file.modified ? formatMediumDate(file.modified) : ""]
                            .filter(Boolean)
                            .join(" · ")}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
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
                    onClick={() => void loadFiles(false, nextToken)}
                  >
                    {t("drive.loadMore")}
                  </button>
                </div>
              ) : null}
            </div>
          )}
        </Panel>
      </div>

      <Dialog
        open={previewFile !== null}
        title={previewFile?.name || t("drive.preview.title")}
        onClose={() => {
          if (!downloading) setPreviewFile(null);
        }}
        actions={
          <>
            <button
              className="btn btn--ghost"
              type="button"
              onClick={() => setPreviewFile(null)}
              disabled={downloading}
            >
              {t("dialog.close")}
            </button>
            {previewFile?.mimeType === DOCS_MIME ? (
              <button className="btn btn--secondary" type="button" onClick={openInDocs}>
                {t("drive.openInDocs")}
              </button>
            ) : null}
            <button
              className="btn btn--primary"
              type="button"
              onClick={() => void downloadSelected()}
              disabled={downloading || previewFile?.mimeType === FOLDER_MIME}
              data-autofocus
            >
              {downloading ? t("drive.downloading") : t("drive.download")}
            </button>
          </>
        }
      >
        {previewFile ? (
          <div className="drive-preview-dialog">
            <p className="drive-preview-meta">
              <span>{fileKind(previewFile.mimeType)}</span>
              {previewFile.modified ? (
                <span>{t("common.modified", { date: formatMediumDate(previewFile.modified) })}</span>
              ) : null}
              {previewFile.size ? <span>{formatBytes(previewFile.size)}</span> : null}
            </p>
            {previewError ? (
              <div className="banner banner--danger banner--inline" role="alert">
                <span className="banner__icon">
                  <AlertIcon size={16} />
                </span>
                <div className="banner__main">
                  <p className="banner__text">
                    {errorText(previewError, t, "drive.preview.failed")}
                  </p>
                </div>
              </div>
            ) : previewLoading ? (
              <div className="skeleton-list" aria-busy="true" aria-label={t("drive.preview.loading")}>
                <div className="skeleton skeleton--title" />
                <div className="skeleton" />
                <div className="skeleton" />
              </div>
            ) : preview?.kind === "text" && preview.text !== null ? (
              <pre className="drive-preview">{preview.text || t("docs.emptyDocument.text")}</pre>
            ) : viewerSrc && preview ? (
              fullscreen ? (
                <div
                  className="drive-lightbox"
                  role="dialog"
                  aria-modal="true"
                  aria-label={previewFile.name || t("drive.preview.title")}
                >
                  <div className="drive-lightbox__bar">
                    <span className="drive-lightbox__name">{previewFile.name}</span>
                    {pageNav}
                    {viewerControls(false)}
                    <button
                      className="btn btn--ghost btn--icon"
                      type="button"
                      onClick={() => setFullscreen(false)}
                      aria-label={t("drive.preview.exitFullscreen")}
                    >
                      <CloseIcon size={18} />
                    </button>
                  </div>
                  <div className="drive-lightbox__stage">
                    <div className="drive-viewer-scroll">{viewerImage}</div>
                  </div>
                </div>
              ) : (
                <div className="drive-viewer">
                  <div className="drive-viewer-bar">
                    {pageNav}
                    {viewerControls(true)}
                  </div>
                  <div className="drive-viewer-scroll">{viewerImage}</div>
                </div>
              )
            ) : preview?.kind === "pdf" ? (
              <p className="empty__text">{t("drive.preview.pdfUnavailable")}</p>
            ) : preview ? (
              <p className="empty__text">{t("drive.preview.unavailable")}</p>
            ) : null}
            {downloadError ? (
              <p className="setting__note" role="alert">
                {errorText(downloadError, t, "drive.downloadFailed")}
              </p>
            ) : null}
            {downloadNotice ? (
              <p className="setting__note drive-download-notice" role="status">
                {downloadNotice}
              </p>
            ) : null}
          </div>
        ) : null}
      </Dialog>
    </>
  );
}
