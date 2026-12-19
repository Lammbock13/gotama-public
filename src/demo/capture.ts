/**
 * Aufnahme-Modus: liefert die Beispielinhalte aus `data.ts` an die
 * vorhandenen Funktionsaufrufe der Oberfläche, ohne die native Schicht zu
 * berühren. Der Schalter wird nur von `scripts/capture-ui.mjs --demo` gesetzt
 * und ist im normalen Betrieb nicht aktiv.
 */

import "./demo.css";
import {
  DEMO_IMAGE_PNG_BASE64,
  DEMO_PDF_PAGES,
  demoAppInfo,
  demoCalendars,
  demoConnection,
  demoDocsContent,
  demoDriveFiles,
  demoEvents,
  demoMail,
  demoPreferences,
  demoProfiles,
  demoSetupStatus,
  demoStorage,
  demoTaskLists,
  demoTasks,
} from "./data";
import type { DocsBlock, DocsDocument, DriveFile, TaskItem } from "../lib/desktop";

export function isDemoCapture(): boolean {
  return typeof window !== "undefined" && window.__GOTAMA_DEMO_CAPTURE__ === true;
}

function demoMailListState(): "ok" | "loading" | "empty" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.mailList ?? "ok";
}

function demoCalendarState(): "ok" | "loading" | "empty" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.calendar ?? "ok";
}

function demoDriveState(): "ok" | "loading" | "empty" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.drive ?? "ok";
}

function demoDocsState(): "ok" | "loading" | "empty" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.docs ?? "ok";
}

function demoTasksState(): "ok" | "loading" | "empty" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.tasks ?? "ok";
}

function demoDocState(): "ok" | "loading" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.doc ?? "ok";
}

function demoSaveState(): "ok" | "saving" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.save ?? "ok";
}

function demoCreateState(): "ok" | "creating" | "error" {
  if (typeof window === "undefined") return "ok";
  return window.__GOTAMA_DEMO_STATE__?.create ?? "ok";
}

const demoDocs = new Map<string, DocsDocument>();
const demoTaskStore = demoTasks.map((task) => ({ ...task }));
let demoTaskSeq = 0;

function findDemoTask(taskId: unknown) {
  return demoTaskStore.find((task) => task.id === taskId);
}
const demoCreatedFiles: DriveFile[] = [];
let demoCreatedSeq = 0;
const DOCS_MIME = "application/vnd.google-apps.document";

function ensureDemoDoc(id: string): DocsDocument | undefined {
  const existing = demoDocs.get(id);
  if (existing) return existing;
  const file = demoDriveFiles.find((entry) => entry.id === id && entry.mimeType === DOCS_MIME);
  if (!file) return undefined;
  const content = demoDocsContent[id] ?? { editable: true, text: "", blocks: [] };
  const document: DocsDocument = {
    documentId: file.id,
    title: file.name,
    revisionId: "demo",
    text: content.text,
    editable: content.editable,
    blocks: content.blocks,
  };
  demoDocs.set(id, document);
  return document;
}

function plainBlocks(text: string): DocsBlock[] {
  return text
    .split("\n")
    .filter((line) => line.trim().length > 0)
    .map((line) => ({ kind: "paragraph" as const, text: line, runs: [{ text: line }] }));
}

/** Antworten auf die Aufrufe, die die Ansichten beim Anzeigen nutzen. */
export function demoInvoke(
  command: string,
  args?: Record<string, unknown>,
): unknown {
  switch (command) {
    case "open_external_link":
      return null;
    case "app_info":
      return demoAppInfo;
    case "update_check":
      return {
        available: false,
        currentVersion: demoAppInfo.version,
        platform: "linux",
        version: null,
        notes: null,
        pubDate: null,
        action: "none",
        manualUrl: null,
      };
    case "update_install":
    case "update_open_download":
      return null;
    case "secure_storage_status":
      return demoStorage;
    case "connection_status":
      return demoConnection;
    case "profiles_list":
      return demoProfiles;
    case "preferences_get":
      return demoPreferences;
    case "preferences_set_scale":
    case "preferences_set_language":
    case "preferences_set_appearance":
    case "preferences_set_accent":
      return demoPreferences;
    case "setup_status":
      return demoSetupStatus;
    case "gmail_messages":
      return demoMail;
    case "calendar_events":
      return demoEvents;
    case "drive_files":
      return demoDriveFiles;
    case "gmail_list": {
      const state = demoMailListState();
      if (state === "loading") return new Promise(() => {});
      if (state === "error") throw { code: "network" };
      if (state === "empty") return { messages: [], nextPageToken: null };
      const unreadOnly = args?.unreadOnly === true;
      const query = typeof args?.query === "string" ? args.query.trim().toLowerCase() : "";
      const messages = demoMail
        .filter((mail) => !unreadOnly || mail.unread)
        .filter(
          (mail) =>
            !query ||
            `${mail.subject} ${mail.from} ${mail.snippet}`.toLowerCase().includes(query),
        );
      return { messages, nextPageToken: null };
    }
    case "gmail_get": {
      const mail = demoMail.find((entry) => entry.id === args?.messageId);
      if (!mail) return undefined;
      return {
        id: mail.id,
        threadId: `thread-${mail.id}`,
        subject: mail.subject,
        from: mail.from,
        fromEmail: mail.fromEmail,
        to: demoConnection.accountEmail ?? "",
        cc: "",
        date: mail.date,
        bodyText: mail.body.join("\n\n"),
        unread: mail.unread,
        attachments: mail.attachments ?? [],
        messageIdHeader: "",
      };
    }
    case "gmail_modify":
    case "gmail_trash":
    case "gmail_untrash":
    case "gmail_batch_modify":
    case "gmail_batch_trash":
    case "gmail_batch_untrash":
      return null;
    case "gmail_send":
      return { id: "demo-sent", threadId: "demo-sent-thread" };
    case "gmail_attachment":
      return { dataBase64: "JVBERi0xLjQK" };
    case "calendar_list":
      return demoCalendars;
    case "calendar_create": {
      const created = {
        id: `demo-created-${Date.now()}`,
        title: String(args?.title ?? ""),
        start: String(args?.start ?? ""),
        end: String(args?.end ?? ""),
        allDay: Boolean(args?.allDay),
        location: typeof args?.location === "string" ? args.location : null,
        description: typeof args?.description === "string" ? args.description : null,
        calendarId: String(args?.calendarId ?? "primary"),
        calendarTitle:
          demoCalendars.find((calendar) => calendar.id === args?.calendarId)?.summary ?? "",
        color:
          demoCalendars.find((calendar) => calendar.id === args?.calendarId)?.backgroundColor ?? null,
      };
      demoEvents.push(created);
      return created;
    }
    case "calendar_range": {
      const state = demoCalendarState();
      if (state === "loading") return new Promise(() => {});
      if (state === "error") throw { code: "network" };
      if (state === "empty") return [];
      const selectedIds = Array.isArray(args?.calendarIds)
        ? (args.calendarIds as string[])
        : [];
      return demoEvents.filter(
        (event) => !event.calendarId || selectedIds.includes(event.calendarId),
      );
    }
    case "drive_list": {
      const state = demoDriveState();
      if (state === "loading") return new Promise(() => {});
      if (state === "error") throw { code: "network" };
      if (state === "empty") return { files: [], nextPageToken: null };
      const query = typeof args?.query === "string" ? args.query.trim().toLowerCase() : "";
      const folderId = typeof args?.folderId === "string" ? args.folderId : "root";
      const files = query
        ? demoDriveFiles.filter((file) => file.name.toLowerCase().includes(query))
        : demoDriveFiles.filter((file) =>
            (file.parents ?? ["root"]).includes(folderId && folderId !== "root" ? folderId : "root"),
          );
      return { files, nextPageToken: null };
    }
    case "drive_preview": {
      const file = demoDriveFiles.find((entry) => entry.id === args?.fileId);
      if (!file) return undefined;
      const base = {
        id: file.id,
        name: file.name,
        mimeType: file.mimeType,
        text: null,
      };
      if (file.mimeType.startsWith("image/")) {
        return { ...base, kind: "image", dataBase64: DEMO_IMAGE_PNG_BASE64 };
      }
      if (file.mimeType === "application/pdf") {
        return {
          ...base,
          kind: "pdf",
          pages: DEMO_PDF_PAGES,
          pageCount: DEMO_PDF_PAGES.length,
        };
      }
      if (file.mimeType === "application/vnd.google-apps.document") {
        return {
          ...base,
          kind: "text",
          text:
            "Projekt Aurora – Zeitplan Q1 2027\n\n" +
            "Januar: Auftakt und Abstimmung der Meilensteine\n" +
            "Februar: Umsetzung der Arbeitspakete 1 und 2\n" +
            "März: Abnahme mit dem Kunden und Übergabe\n\n" +
            "Dieser Text stammt aus dem Demo-Modus.",
        };
      }
      if (file.mimeType === "application/vnd.google-apps.spreadsheet") {
        return {
          ...base,
          kind: "text",
          text:
            "Kategorie;Plan;Ist\n" +
            "Personal;42000;39800\n" +
            "Infrastruktur;18500;17900\n" +
            "Reisekosten;6200;5400\n" +
            "Summe;66700;63100",
        };
      }
      if (file.mimeType === "application/vnd.google-apps.presentation") {
        return {
          ...base,
          kind: "text",
          text:
            "Präsentation Kundenabend\n\n" +
            "1. Begrüßung\n2. Projekt Aurora in Kürze\n3. Zeitplan und nächste Schritte\n4. Fragen",
        };
      }
      if (file.mimeType === "application/vnd.openxmlformats-officedocument.wordprocessingml.document") {
        return {
          ...base,
          kind: "text",
          text:
            "Angebot Kunde – Projekt Aurora\n\n" +
            "Sehr geehrte Frau Hoffmann,\n\nvielen Dank für das Gespräch. " +
            "Wir bieten die Begleitung des Projekts Aurora mit folgenden Leistungen an:\n\n" +
            "· Konzeption und Abstimmung des Zeitplans\n" +
            "· Umsetzung der Arbeitspakete 1 bis 3\n" +
            "· Dokumentation und Übergabe\n\n" +
            "Der Gesamtpreis beträgt 18.400 EUR netto.\n\n" +
            "Mit freundlichen Grüßen\nJonas Becker\n\n" +
            "Dieser Text stammt aus dem Demo-Modus.",
        };
      }
      if (
        file.mimeType === "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" ||
        file.mimeType === "application/vnd.openxmlformats-officedocument.presentationml.presentation"
      ) {
        return {
          ...base,
          kind: "text",
          text: "Beispielinhalt der Office-Datei.\n\nDieser Text stammt aus dem Demo-Modus.",
        };
      }
      if (file.mimeType.startsWith("text/")) {
        return {
          ...base,
          kind: "text",
          text:
            "Protokoll Workshop 03.12.\n\n" +
            "Teilnehmende: Lena Hoffmann, Jonas Becker, Mira Sandberg\n\n" +
            "1. Rückblick auf die abgeschlossenen Arbeitspakete\n" +
            "2. Offene Punkte: Freigabe der Folien, Termin mit dem Einkauf\n" +
            "3. Nächste Schritte bis zum Kundenabend\n\n" +
            "Dieser Text stammt aus dem Demo-Modus.",
        };
      }
      return { ...base, kind: "none" };
    }
    case "drive_download": {
      const file = demoDriveFiles.find((entry) => entry.id === args?.fileId);
      if (!file) throw { code: "not_found" };
      const isGoogle = file.mimeType.startsWith("application/vnd.google-apps.");
      return {
        filename: isGoogle ? `${file.name}.pdf` : file.name,
        mimeType: isGoogle ? "application/pdf" : file.mimeType || "application/octet-stream",
        dataBase64: "JVBERi0xLjQK",
      };
    }
    case "docs_list": {
      const state = demoDocsState();
      const files = [
        ...demoCreatedFiles,
        ...demoDriveFiles.filter((file) => file.mimeType === DOCS_MIME),
      ];
      if (state === "loading") {
        return new Promise((resolve) => {
          setTimeout(() => resolve(files), 1500);
        });
      }
      if (state === "error") throw { code: "network" };
      if (state === "empty") return [];
      return files;
    }
    case "docs_get": {
      const state = demoDocState();
      if (state === "loading") return new Promise(() => {});
      if (state === "error") throw { code: "network" };
      const doc = ensureDemoDoc(String(args?.documentId ?? ""));
      if (!doc) return undefined;
      return doc;
    }
    case "docs_update": {
      const state = demoSaveState();
      if (state === "error") throw { code: "network" };
      const id = String(args?.documentId ?? "");
      const existing = ensureDemoDoc(id);
      if (!existing) throw { code: "not_found" };
      if (!existing.editable) throw { code: "doc_complex" };
      const blocks = Array.isArray(args?.blocks)
        ? (args.blocks as DocsBlock[]).map((block) => ({
            ...block,
            text:
              block.kind === "image" || block.kind === "table"
                ? ""
                : (block.runs ?? []).map((run) => run.text).join(""),
          }))
        : plainBlocks(String(args?.text ?? ""));
      const text = blocks
        .filter((block) => block.kind !== "image" && block.kind !== "table")
        .map((block) => block.text ?? "")
        .join("\n");
      const updated: DocsDocument = {
        ...existing,
        revisionId: `demo-${Date.now()}`,
        text,
        blocks,
      };
      const apply = () => {
        demoDocs.set(id, updated);
        return updated;
      };
      if (state === "saving") {
        return new Promise((resolve) => {
          setTimeout(() => resolve(apply()), 2500);
        });
      }
      return apply();
    }
    case "docs_create": {
      const state = demoCreateState();
      if (state === "error") throw { code: "network" };
      const title = String(args?.title ?? "").trim();
      if (!title) throw { code: "doc_title_required" };
      if (title.length > 200) throw { code: "doc_title_too_long" };
      const create = () => {
        demoCreatedSeq += 1;
        const id = `demo-created-${demoCreatedSeq}`;
        const document: DocsDocument = {
          documentId: id,
          title,
          revisionId: "demo-new",
          text: "",
          editable: true,
          blocks: [],
        };
        demoDocs.set(id, document);
        demoCreatedFiles.unshift({
          id,
          name: title,
          mimeType: DOCS_MIME,
          modified: new Date().toISOString(),
          size: null,
          parents: ["root"],
        });
        return document;
      };
      if (state === "creating") {
        return new Promise((resolve) => {
          setTimeout(() => resolve(create()), 2500);
        });
      }
      return create();
    }
    case "tasks_lists":
      return demoTaskLists;
    case "tasks_list": {
      const state = demoTasksState();
      if (state === "error") throw { code: "network" };
      if (state === "empty") return [];
      const listId = typeof args?.listId === "string" ? args.listId : "";
      const showCompleted = args?.showCompleted === true;
      const rows = demoTaskStore.filter(
        (task) =>
          task.listId === listId &&
          (showCompleted || task.status !== "completed"),
      );
      if (state === "loading") {
        return new Promise((resolve) => {
          setTimeout(() => resolve(rows), 1500);
        });
      }
      return rows;
    }
    case "task_create": {
      demoTaskSeq += 1;
      const listId = typeof args?.listId === "string" ? args.listId : "";
      const task: TaskItem = {
        id: `demo-task-new-${demoTaskSeq}`,
        listId,
        title: String(args?.title ?? ""),
        notes: typeof args?.notes === "string" ? args.notes : null,
        due: typeof args?.due === "string" ? args.due : null,
        status: "needsAction",
        completed: null,
        parent: null,
        updated: new Date().toISOString(),
      };
      demoTaskStore.unshift(task);
      return task;
    }
    case "task_update": {
      const task = findDemoTask(args?.taskId);
      if (!task) throw { code: "not_found" };
      if (typeof args?.title === "string") task.title = args.title;
      task.notes = typeof args?.notes === "string" ? args.notes : null;
      task.due = typeof args?.due === "string" ? args.due : null;
      task.updated = new Date().toISOString();
      return { ...task };
    }
    case "task_set_completed": {
      const task = findDemoTask(args?.taskId);
      if (!task) throw { code: "not_found" };
      const completed = args?.completed === true;
      task.status = completed ? "completed" : "needsAction";
      task.completed = completed ? new Date().toISOString() : null;
      task.updated = new Date().toISOString();
      return { ...task };
    }
    case "task_delete": {
      const index = demoTaskStore.findIndex((task) => task.id === args?.taskId);
      if (index >= 0) demoTaskStore.splice(index, 1);
      return null;
    }
    default:
      return undefined;
  }
}
