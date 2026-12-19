import { demoInvoke, isDemoCapture } from "../demo/capture";

/** Antwort aus dem lokalen Cache oder frisch von Google. */
export interface Cached<T> {
  data: T;
  fromCache: boolean;
  stale: boolean;
  updatedAt: number | null;
}

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
}

export interface SecureStorageStatus {
  available: boolean;
  backend: string;
  messageCode: string;
}

export interface ConnectionStatus {
  configured: boolean;
  connected: boolean;
  persistent: boolean;
  connectedAt: number | null;
  scopes: string[];
  storageAvailable: boolean;
  needsReauth: boolean;
  accountNoteCode: string;
  accountEmail: string | null;
}

export interface ProfileSummary {
  id: string;
  accountEmail: string | null;
  connectedAt: number | null;
  scopes: string[];
  active: boolean;
  persistent: boolean;
  connected: boolean;
  needsReauth: boolean;
}

export interface UiPreferences {
  uiScale: string;
  language: string | null;
  appearance: string;
  accent: string;
}

export interface SetupStatus {
  completed: boolean;
  dismissed: boolean;
  showWizard: boolean;
  completedAt: number | null;
  configured: boolean;
  connected: boolean;
}

export interface ErrorPayload {
  code: string;
  params?: Record<string, unknown> | null;
}

export interface DisconnectOutcome {
  revoked: boolean;
  warning: ErrorPayload | null;
}

export interface VerifyResult {
  ok: boolean;
  listCount: number;
}

export interface ServiceCheck {
  id: string;
  ok: boolean;
  code: string | null;
  params?: Record<string, unknown> | null;
}

export interface TaskList {
  id: string;
  title: string;
  updated: string | null;
}

export interface MailMessage {
  id: string;
  subject: string;
  from: string;
  date: string;
  snippet: string;
  threadId?: string;
  fromEmail?: string;
  to?: string;
  unread?: boolean;
}

export interface GmailListResult {
  messages: MailMessage[];
  nextPageToken: string | null;
}

export interface GmailAttachment {
  id: string;
  filename: string;
  mimeType: string;
  size: number;
}

export interface GmailDetail {
  id: string;
  threadId: string;
  subject: string;
  from: string;
  fromEmail: string;
  to: string;
  cc: string;
  date: string;
  bodyText: string;
  unread: boolean;
  attachments: GmailAttachment[];
  messageIdHeader: string;
}

export interface GmailSendResult {
  id: string;
  threadId: string;
}

export interface CalendarInfo {
  id: string;
  summary: string;
  primary: boolean;
  backgroundColor: string | null;
  foregroundColor: string | null;
  accessRole: string | null;
  selected: boolean | null;
}

export interface CalendarEventItem {
  id: string;
  title: string;
  start: string;
  end: string | null;
  allDay: boolean;
  location: string | null;
  description?: string | null;
  calendarId?: string;
  calendarTitle?: string;
  color?: string | null;
  eventType?: string | null;
}

export interface NewCalendarEventInput {
  calendarId: string;
  title: string;
  start: string;
  end: string;
  allDay: boolean;
  location?: string | null;
  description?: string | null;
}

export interface DriveFile {
  id: string;
  name: string;
  mimeType: string;
  modified: string | null;
  size: string | null;
  parents?: string[];
}

export interface DriveListResult {
  files: DriveFile[];
  nextPageToken: string | null;
}

export interface DrivePreview {
  id: string;
  name: string;
  mimeType: string;
  kind: "text" | "image" | "pdf" | "none";
  text: string | null;
  dataBase64?: string;
  pages?: string[];
  pageCount?: number;
}

export interface DriveDownload {
  filename: string;
  mimeType: string;
  dataBase64: string;
}

export interface SavedDownload {
  filename: string;
  location: string;
}

export interface DocsRun {
  text: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  link?: string;
}

export interface DocsBlock {
  kind: "title" | "subtitle" | "heading" | "paragraph" | "listItem" | "table" | "image";
  level?: number;
  runs?: DocsRun[];
  text?: string;
  ordered?: boolean;
  rows?: string[][];
  uri?: string;
  alignment?: "LEFT" | "CENTER" | "RIGHT" | "JUSTIFIED";
}

export interface DocsDocument {
  documentId: string;
  title: string;
  revisionId: string;
  text: string;
  editable: boolean;
  blocks?: DocsBlock[];
}

export interface TaskItem {
  id: string;
  listId: string;
  title: string;
  notes: string | null;
  due: string | null;
  status: string;
  completed: string | null;
  parent: string | null;
  updated: string | null;
}

/** Ereignis, wenn sich der Verbindungsstatus ändert (verbinden/trennen). */
export const CONNECTION_EVENT = "gotama:connection-changed";

/** Ereignis, wenn das aktive Profil wechselt oder ein Profil hinzukommt. */
export const PROFILE_EVENT = "gotama:profile-changed";

export function announceConnectionChange(): void {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new Event(CONNECTION_EVENT));
  }
}

export function announceProfileChange(): void {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new Event(PROFILE_EVENT));
  }
}

/**
 * Die Oberfläche läuft auch im Browser (Vite-Vorschau). Tauri-Aufrufe sind
 * dort nicht verfügbar und liefern null.
 */
export function isDesktop(): boolean {
  return (
    isDemoCapture() ||
    (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window)
  );
}

/** Fehler der nativen Schicht. Die Kennung übersetzt die Oberfläche. */
export class DesktopError extends Error {
  readonly code: string;
  readonly params?: Record<string, unknown> | null;

  constructor(code: string, params?: Record<string, unknown> | null) {
    super(code);
    this.name = "DesktopError";
    this.code = code;
    this.params = params;
  }
}

function toDesktopError(raw: unknown): DesktopError {
  if (typeof raw === "object" && raw !== null && "code" in raw) {
    const record = raw as { code: unknown; params?: unknown };
    const params =
      typeof record.params === "object" && record.params !== null
        ? (record.params as Record<string, unknown>)
        : undefined;
    return new DesktopError(String(record.code), params);
  }

  return new DesktopError("internal");
}

async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  /* Aufnahme-Modus: Antworten kommen aus den Beispielinhalten, nicht aus der
   * nativen Schicht. Im normalen Betrieb ist der Schalter nicht gesetzt. */
  if (isDemoCapture()) {
    try {
      const value = demoInvoke(command, args);
      if (value !== undefined) return value as T;
    } catch (error) {
      throw toDesktopError(error);
    }
    throw new DesktopError("internal");
  }

  try {
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<T>(command, args);
  } catch (error) {
    throw toDesktopError(error);
  }
}

/** Wie invokeCommand, liefert aber die Cache-Hülle der Listen- und Detailbefehle. */
async function invokeCached<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<Cached<T>> {
  if (isDemoCapture()) {
    const data = await invokeCommand<T>(command, args);
    return { data, fromCache: false, stale: false, updatedAt: null };
  }
  return invokeCommand<Cached<T>>(command, args);
}

export async function getAppInfo(): Promise<AppInfo | null> {
  if (!isDesktop()) return null;

  try {
    return await invokeCommand<AppInfo>("app_info");
  } catch {
    return null;
  }
}

export interface UpdateStatus {
  available: boolean;
  currentVersion: string;
  platform: string;
  version: string | null;
  notes: string | null;
  pubDate: string | null;
  action: "auto" | "browser" | "apt" | "none";
  manualUrl: string | null;
}

/** Prüft den festen Update-Kanal. Gibt null zurück, wenn die Prüfung scheitert. */
export async function checkForUpdates(): Promise<UpdateStatus | null> {
  if (!isDesktop()) return null;
  try {
    return await invokeCommand<UpdateStatus>("update_check");
  } catch {
    return null;
  }
}

/** Lädt und installiert das Update (nur Windows; sonst Fehler). */
export async function installUpdate(): Promise<void> {
  await invokeCommand<void>("update_install");
}

/** Öffnet die Download-Adresse aus dem geprüften Manifest im Browser. */
export async function openUpdateDownload(): Promise<void> {
  await invokeCommand<void>("update_open_download");
}

export async function getSecureStorageStatus(): Promise<SecureStorageStatus | null> {
  if (!isDesktop()) return null;

  try {
    return await invokeCommand<SecureStorageStatus>("secure_storage_status");
  } catch {
    return null;
  }
}

export async function getConnectionStatus(): Promise<ConnectionStatus | null> {
  if (!isDesktop()) return null;

  try {
    return await invokeCommand<ConnectionStatus>("connection_status");
  } catch {
    return null;
  }
}

export type ExternalLinkTarget = "mcww" | "email" | "phone";

/** Öffnet einen bekannten Link im Systembrowser (Desktop und Android). */
export async function openExternalLink(target: ExternalLinkTarget): Promise<void> {
  if (!isDesktop()) return;
  await invokeCommand<void>("open_external_link", { target });
}

export async function connectAccount(): Promise<ConnectionStatus> {
  return invokeCommand<ConnectionStatus>("oauth_connect");
}

/** Verbindet ein weiteres Google-Konto als eigenes Profil. */
export async function addProfileAccount(): Promise<ConnectionStatus> {
  return invokeCommand<ConnectionStatus>("oauth_add_profile");
}

export async function getProfiles(): Promise<ProfileSummary[] | null> {
  if (!isDesktop()) return null;

  try {
    return await invokeCommand<ProfileSummary[]>("profiles_list");
  } catch {
    return null;
  }
}

export async function switchProfile(profileId: string): Promise<ConnectionStatus> {
  return invokeCommand<ConnectionStatus>("profile_switch", { profileId });
}

export async function getUiPreferences(): Promise<UiPreferences | null> {
  if (!isDesktop()) return null;

  try {
    return await invokeCommand<UiPreferences>("preferences_get");
  } catch {
    return null;
  }
}

export async function setUiScalePreference(scale: string): Promise<UiPreferences> {
  return invokeCommand<UiPreferences>("preferences_set_scale", { scale });
}

export async function setLanguagePreference(language: string): Promise<UiPreferences> {
  return invokeCommand<UiPreferences>("preferences_set_language", { language });
}

export async function setAppearancePreference(appearance: string): Promise<UiPreferences> {
  return invokeCommand<UiPreferences>("preferences_set_appearance", { appearance });
}

export async function setAccentPreference(accent: string): Promise<UiPreferences> {
  return invokeCommand<UiPreferences>("preferences_set_accent", { accent });
}

/** Beendet das Warten auf die Browser-Bestätigung. */
export async function cancelConnect(): Promise<void> {
  await invokeCommand<void>("oauth_cancel");
}

export async function getSetupStatus(): Promise<SetupStatus | null> {
  if (!isDesktop()) return null;

  try {
    return await invokeCommand<SetupStatus>("setup_status");
  } catch {
    return null;
  }
}

export async function completeSetup(): Promise<SetupStatus> {
  return invokeCommand<SetupStatus>("setup_complete");
}

/** „Später einrichten“: nicht erneut automatisch beim Start anbieten. */
export async function dismissSetup(): Promise<SetupStatus> {
  return invokeCommand<SetupStatus>("setup_dismiss");
}

export async function resetSetup(): Promise<SetupStatus> {
  return invokeCommand<SetupStatus>("setup_reset");
}

export async function verifyConnection(): Promise<VerifyResult> {
  return invokeCommand<VerifyResult>("connection_verify");
}

/** Prüft Gmail, Kalender, Tasks, Drive und Docs mit einem echten Aufruf. */
export async function checkServices(): Promise<ServiceCheck[]> {
  return invokeCommand<ServiceCheck[]>("services_check");
}

export async function disconnectAccount(): Promise<DisconnectOutcome> {
  return invokeCommand<DisconnectOutcome>("connection_disconnect");
}

export async function listGmailMessages(refresh = false): Promise<Cached<MailMessage[]>> {
  return invokeCached<MailMessage[]>("gmail_messages", { refresh });
}

export async function listCalendarEvents(refresh = false): Promise<Cached<CalendarEventItem[]>> {
  return invokeCached<CalendarEventItem[]>("calendar_events", { refresh });
}

export async function listDriveFiles(refresh = false): Promise<Cached<DriveFile[]>> {
  return invokeCached<DriveFile[]>("drive_files", { refresh });
}

export async function listTaskLists(refresh = false): Promise<Cached<TaskList[]>> {
  return invokeCached<TaskList[]>("tasks_lists", { refresh });
}

export async function listTasks(
  listId: string,
  showCompleted: boolean,
  refresh = false,
): Promise<Cached<TaskItem[]>> {
  return invokeCached<TaskItem[]>("tasks_list", { listId, showCompleted, refresh });
}

export async function createTask(input: {
  listId: string;
  title: string;
  notes?: string;
  due?: string;
}): Promise<TaskItem> {
  return invokeCommand<TaskItem>("task_create", {
    listId: input.listId,
    title: input.title,
    notes: input.notes ?? null,
    due: input.due ?? null,
  });
}

export async function updateTask(input: {
  listId: string;
  taskId: string;
  title?: string;
  notes?: string;
  due?: string;
}): Promise<TaskItem> {
  return invokeCommand<TaskItem>("task_update", {
    listId: input.listId,
    taskId: input.taskId,
    title: input.title ?? null,
    notes: input.notes ?? null,
    due: input.due ?? null,
  });
}

export async function setTaskCompleted(input: {
  listId: string;
  taskId: string;
  completed: boolean;
}): Promise<TaskItem> {
  return invokeCommand<TaskItem>("task_set_completed", {
    listId: input.listId,
    taskId: input.taskId,
    completed: input.completed,
  });
}

export async function deleteTask(listId: string, taskId: string): Promise<void> {
  await invokeCommand<void>("task_delete", { listId, taskId });
}

export async function listMail(input: {
  folder: string;
  unreadOnly: boolean;
  query: string;
  pageToken?: string | null;
  refresh?: boolean;
}): Promise<Cached<GmailListResult>> {
  return invokeCached<GmailListResult>("gmail_list", {
    folder: input.folder,
    unreadOnly: input.unreadOnly,
    query: input.query,
    pageToken: input.pageToken ?? null,
    refresh: input.refresh ?? false,
  });
}

export async function getMail(messageId: string, refresh = false): Promise<Cached<GmailDetail>> {
  return invokeCached<GmailDetail>("gmail_get", { messageId, refresh });
}

/** Lädt Mail-Inhalte im Hintergrund in den lokalen Cache (ohne Warten). */
export function prefetchMailDetails(messageIds: string[]): void {
  if (!isDesktop() || isDemoCapture() || messageIds.length === 0) return;
  void invokeCommand<void>("gmail_prefetch", { messageIds }).catch(() => {});
}

export async function modifyMail(
  messageId: string,
  addLabels: string[],
  removeLabels: string[],
): Promise<void> {
  await invokeCommand<void>("gmail_modify", { messageId, addLabels, removeLabels });
}

export async function trashMail(messageId: string): Promise<void> {
  await invokeCommand<void>("gmail_trash", { messageId });
}

export async function untrashMail(messageId: string): Promise<void> {
  await invokeCommand<void>("gmail_untrash", { messageId });
}

export async function batchModifyMail(
  messageIds: string[],
  addLabels: string[],
  removeLabels: string[],
): Promise<void> {
  await invokeCommand<void>("gmail_batch_modify", { messageIds, addLabels, removeLabels });
}

export async function batchTrashMail(messageIds: string[]): Promise<void> {
  await invokeCommand<void>("gmail_batch_trash", { messageIds });
}

export async function batchUntrashMail(messageIds: string[]): Promise<void> {
  await invokeCommand<void>("gmail_batch_untrash", { messageIds });
}

export async function sendMail(input: {
  to: string;
  cc?: string;
  subject: string;
  body: string;
  threadId?: string | null;
  inReplyTo?: string | null;
  references?: string | null;
}): Promise<GmailSendResult> {
  return invokeCommand<GmailSendResult>("gmail_send", {
    to: input.to,
    cc: input.cc ?? null,
    subject: input.subject,
    body: input.body,
    threadId: input.threadId ?? null,
    inReplyTo: input.inReplyTo ?? null,
    references: input.references ?? null,
  });
}

export async function getMailAttachment(
  messageId: string,
  attachmentId: string,
): Promise<string> {
  const result = await invokeCommand<{ dataBase64: string }>("gmail_attachment", {
    messageId,
    attachmentId,
  });
  return result.dataBase64;
}

export async function listCalendars(refresh = false): Promise<Cached<CalendarInfo[]>> {
  return invokeCached<CalendarInfo[]>("calendar_list", { refresh });
}

export async function listCalendarRange(input: {
  timeMin: string;
  timeMax: string;
  calendarIds: string[];
  refresh?: boolean;
}): Promise<Cached<CalendarEventItem[]>> {
  return invokeCached<CalendarEventItem[]>("calendar_range", {
    timeMin: input.timeMin,
    timeMax: input.timeMax,
    calendarIds: input.calendarIds,
    refresh: input.refresh ?? false,
  });
}

export async function createCalendarEvent(
  input: NewCalendarEventInput,
): Promise<CalendarEventItem> {
  return invokeCommand<CalendarEventItem>("calendar_create", {
    calendarId: input.calendarId,
    title: input.title,
    start: input.start,
    end: input.end,
    allDay: input.allDay,
    location: input.location ?? null,
    description: input.description ?? null,
  });
}

export async function listDrive(input: {
  folderId?: string | null;
  query?: string | null;
  pageToken?: string | null;
  refresh?: boolean;
}): Promise<Cached<DriveListResult>> {
  return invokeCached<DriveListResult>("drive_list", {
    folderId: input.folderId ?? null,
    query: input.query ?? null,
    pageToken: input.pageToken ?? null,
    refresh: input.refresh ?? false,
  });
}

export async function previewDriveFile(fileId: string): Promise<DrivePreview> {
  return invokeCommand<DrivePreview>("drive_preview", { fileId });
}

export async function downloadDriveFile(fileId: string): Promise<DriveDownload> {
  return invokeCommand<DriveDownload>("drive_download", { fileId });
}

/** Speichert eine Datei auf Android im Ordner „Downloads“. */
export async function saveDownloadToDevice(input: {
  filename: string;
  mimeType: string;
  dataBase64: string;
}): Promise<SavedDownload> {
  return invokeCommand<SavedDownload>("download_save", {
    filename: input.filename,
    mimeType: input.mimeType,
    dataBase64: input.dataBase64,
  });
}

export async function listDocs(refresh = false): Promise<Cached<DriveFile[]>> {
  return invokeCached<DriveFile[]>("docs_list", { refresh });
}

export async function getDoc(documentId: string, refresh = false): Promise<Cached<DocsDocument>> {
  return invokeCached<DocsDocument>("docs_get", { documentId, refresh });
}

export async function updateDoc(documentId: string, blocks: DocsBlock[]): Promise<DocsDocument> {
  return invokeCommand<DocsDocument>("docs_update", { documentId, blocks });
}

export async function createDoc(title: string): Promise<DocsDocument> {
  return invokeCommand<DocsDocument>("docs_create", { title });
}
