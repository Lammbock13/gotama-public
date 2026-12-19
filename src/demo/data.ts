/**
 * Demo-Modus für die Aufnahmen der Landing-Page.
 *
 * Diese Datei enthält ausschließlich erfundene Beispielinhalte (Blindtexte)
 * für Gmail, Google Kalender, Google Tasks, Google Drive und Google Docs.
 * Sie wird nur genutzt, wenn die Aufnahme den Schalter
 * `window.__GOTAMA_DEMO_CAPTURE__` setzt. Im normalen Betrieb bleibt der
 * Demo-Modus aus; die App zeigt dann weiterhin den echten Zustand.
 *
 * Alle Namen, Adressen, Termine, Aufgaben und Dateien sind erfunden.
 */

import type {
  AppInfo,
  CalendarEventItem,
  CalendarInfo,
  ConnectionStatus,
  DocsBlock,
  DriveFile,
  GmailAttachment,
  MailMessage,
  ProfileSummary,
  SecureStorageStatus,
  SetupStatus,
  TaskItem,
  TaskList,
  UiPreferences,
} from "../lib/desktop";

export interface DemoMail extends MailMessage {
  fromEmail: string;
  unread: boolean;
  body: string[];
  attachments?: GmailAttachment[];
}

const now = new Date();

function at(daysFromToday: number, hour = 9, minute = 0): string {
  const date = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() + daysFromToday,
    hour,
    minute,
    0,
    0,
  );
  return date.toISOString();
}

function day(daysFromToday: number): string {
  const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + daysFromToday);
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const dayOfMonth = String(date.getDate()).padStart(2, "0");
  return `${date.getFullYear()}-${month}-${dayOfMonth}`;
}

export const DEMO_ACCOUNT = "lena.hoffmann@example.com";

const SCOPES = [
  "openid",
  "email",
  "tasks",
  "gmail.modify",
  "gmail.send",
  "calendar.events",
  "calendar.calendarlist.readonly",
  "drive.file",
  "drive.readonly",
  "documents",
];

const connectedAt = Math.floor((Date.now() - 15 * 24 * 60 * 60 * 1000) / 1000);

export const demoConnection: ConnectionStatus = {
  configured: true,
  connected: true,
  persistent: true,
  connectedAt,
  scopes: SCOPES,
  storageAvailable: true,
  needsReauth: false,
  accountNoteCode: "emailConfirmed",
  accountEmail: DEMO_ACCOUNT,
};

export const demoProfiles: ProfileSummary[] = [
  {
    id: "demo-profile-1",
    accountEmail: DEMO_ACCOUNT,
    connectedAt,
    scopes: SCOPES,
    active: true,
    persistent: true,
    connected: true,
    needsReauth: false,
  },
];

export const demoSetupStatus: SetupStatus = {
  completed: true,
  dismissed: true,
  showWizard: false,
  completedAt: connectedAt,
  configured: true,
  connected: true,
};

export const demoPreferences: UiPreferences = {
  uiScale: "standard",
  language: null,
  appearance: "standard",
  accent: "#3e3557",
};

export const demoAppInfo: AppInfo = {
  name: "Gotama",
  version: "0.1.10",
  platform: "Linux",
};

export const demoStorage: SecureStorageStatus = {
  available: true,
  backend: "system",
  messageCode: "available",
};

export const demoMail: DemoMail[] = [
  {
    id: "demo-mail-1",
    subject: "Projekt Aurora: Abstimmung zum Zeitplan",
    from: "Jonas Becker",
    fromEmail: "jonas.becker@example.com",
    date: at(0, 9, 12),
    snippet:
      "Anbei der aktualisierte Zeitplan für das Projekt Aurora. Bitte gebt bis Freitag kurz Rückmeldung, ob die Meilensteine so passen.",
    unread: true,
    attachments: [
      {
        id: "demo-attachment-1",
        filename: "Zeitplan_Aurora.pdf",
        mimeType: "application/pdf",
        size: 248832,
      },
    ],
    body: [
      "Hallo Lena,",
      "anbei der aktualisierte Zeitplan für das Projekt Aurora. Die ersten beiden Arbeitspakete schließen wir wie besprochen diese Woche ab. Die Abstimmung mit dem Einkauf ist für Montag vorgesehen.",
      "Der Auftakt mit dem Kunden ist für Dienstag um 10 Uhr angesetzt. Bitte prüf noch, ob die Folien zur Architektur Ergänzungen brauchen. Raum 3.14 ist reserviert, der Beamer ist frei.",
      "Viele Grüße\nJonas",
    ],
  },
  {
    id: "demo-mail-2",
    subject: "Notizen zum Kundenabend am Donnerstag",
    from: "Mira Sandberg",
    fromEmail: "mira.sandberg@example.com",
    date: at(-1, 16, 40),
    snippet:
      "Die Agenda steht: Begrüßung, kurze Demo, Fragen. Die Präsentation liegt im Projektordner, Folien 1 bis 12 sind final.",
    unread: true,
    body: [
      "Hallo zusammen,",
      "die Agenda für den Kundenabend steht: Begrüßung, kurze Demo und offene Fragen. Die Präsentation liegt im Projektordner, die Folien 1 bis 12 sind final.",
      "Bitte seid ab 17:30 Uhr im Foyer, damit wir die Technik noch testen können.",
      "Grüße\nMira",
    ],
  },
  {
    id: "demo-mail-3",
    subject: "Rechnung 2026-1187 zur Freigabe",
    from: "Tobias Krüger",
    fromEmail: "tobias.krueger@example.com",
    date: at(-2, 11, 5),
    snippet:
      "Die Rechnung für die Servermiete liegt zur Freigabe bereit. Betrag 148,50 EUR, Zahlungsziel 30 Tage.",
    unread: false,
    body: [
      "Hallo Lena,",
      "die Rechnung für die Servermiete liegt zur Freigabe bereit. Der Betrag liegt bei 148,50 EUR, das Zahlungsziel bei 30 Tagen.",
      "Sag kurz Bescheid, wenn wir sie so anweisen können.",
      "Viele Grüße\nTobias",
    ],
  },
  {
    id: "demo-mail-4",
    subject: "Buchungsbestätigung: Zug nach Hamburg",
    from: "Reiseportal",
    fromEmail: "buchung@example.com",
    date: at(-3, 7, 50),
    snippet:
      "Ihre Buchung für Freitag, 08:14 Uhr ab Karlsruhe Hauptbahnhof. Sitzplatz 42, Wagen 7.",
    unread: false,
    body: [
      "Guten Tag Frau Hoffmann,",
      "vielen Dank für Ihre Buchung. Ihre Fahrt beginnt am Freitag um 08:14 Uhr ab Karlsruhe Hauptbahnhof. Sitzplatz 42, Wagen 7.",
      "Bitte halten Sie die Buchungsnummer am Bahnsteig bereit.",
      "Ihr Reiseportal",
    ],
  },
  {
    id: "demo-mail-5",
    subject: "Projektauftakt nächste Woche: Raum und Technik",
    from: "Sarah Winter",
    fromEmail: "sarah.winter@example.com",
    date: at(-4, 15, 20),
    snippet:
      "Wir starten das neue Projekt am Dienstag um 10 Uhr in Raum 3.14. Beamer ist reserviert, Getränke organisiere ich.",
    unread: false,
    body: [
      "Hallo Lena,",
      "wir starten das neue Projekt am Dienstag um 10 Uhr in Raum 3.14. Der Beamer ist reserviert, um Getränke kümmere ich mich.",
      "Wenn du noch Folien vorbereitest, schick sie mir bitte bis Montagabend.",
      "Liebe Grüße\nSarah",
    ],
  },
  {
    id: "demo-mail-6",
    subject: "Urlaubsantrag bestätigt",
    from: "Team Personal",
    fromEmail: "personal@example.com",
    date: at(-6, 8, 30),
    snippet:
      "Ihr Antrag für den 23. bis 30. Dezember wurde genehmigt. Die Vertretung übernimmt Jonas Becker.",
    unread: false,
    body: [
      "Hallo Frau Hoffmann,",
      "Ihr Antrag für den 23. bis 30. Dezember wurde genehmigt. Die Vertretung übernimmt Jonas Becker.",
      "Wir wünschen Ihnen erholsame Feiertage.",
      "Team Personal",
    ],
  },
  {
    id: "demo-mail-7",
    subject: "Wochenrückblick: Fünf Tipps für ruhigeres Arbeiten",
    from: "Wochenrückblick",
    fromEmail: "wochenrueckblick@example.com",
    date: at(-8, 17, 45),
    snippet:
      "Diese Woche im Rückblick: Posteingang aufräumen, Termine bündeln und Aufgaben in kleine Schritte teilen.",
    unread: false,
    body: [
      "Hallo,",
      "diese Woche im Rückblick: Posteingang aufräumen, Termine bündeln und Aufgaben in kleine Schritte teilen.",
      "Dazu ein kurzer Blick auf die Werkzeuge, die wir diese Woche ausprobiert haben.",
      "Euer Wochenrückblick",
    ],
  },
];

export const demoCalendars: CalendarInfo[] = [
  {
    id: "primary",
    summary: "Primär",
    primary: true,
    backgroundColor: "#3e3557",
    foregroundColor: "#ffffff",
    accessRole: "owner",
    selected: true,
  },
  {
    id: "work@example.com",
    summary: "Arbeit",
    primary: false,
    backgroundColor: "#2f6f8f",
    foregroundColor: "#ffffff",
    accessRole: "writer",
    selected: true,
  },
  {
    id: "family@example.com",
    summary: "Privat",
    primary: false,
    backgroundColor: "#8f5a2f",
    foregroundColor: "#ffffff",
    accessRole: "reader",
    selected: true,
  },
  {
    id: "de.german#holiday@group.v.calendar.google.com",
    summary: "Feiertage in Deutschland",
    primary: false,
    backgroundColor: "#8f5a2f",
    foregroundColor: "#ffffff",
    accessRole: "reader",
    selected: true,
  },
];

export const demoEvents: CalendarEventItem[] = [
  {
    id: "demo-event-1",
    title: "Projekt Aurora: Abstimmung",
    start: at(0, 10, 0),
    end: at(0, 11, 0),
    allDay: false,
    location: "Raum 3.14",
    description: "Agenda: Zeitplan, offene Punkte und nächste Schritte für das Projekt Aurora.",
    calendarId: "primary",
    calendarTitle: "Primär",
    color: "#3e3557",
  },
  {
    id: "demo-event-2",
    title: "Jour fixe mit dem Designteam",
    start: at(0, 14, 30),
    end: at(0, 15, 30),
    allDay: false,
    location: "Videokonferenz",
    description: "Kurzer Austausch zu laufenden Designaufgaben und offenen Fragen.",
    calendarId: "work@example.com",
    calendarTitle: "Arbeit",
    color: "#2f6f8f",
  },
  {
    id: "demo-event-3",
    title: "Kundenabend vorbereiten",
    start: at(1, 16, 0),
    end: at(1, 17, 30),
    allDay: false,
    location: "Firmengebäude",
    calendarId: "work@example.com",
    calendarTitle: "Arbeit",
    color: "#2f6f8f",
  },
  {
    id: "demo-event-4",
    title: "Projektauftakt Logistik",
    start: at(2, 10, 0),
    end: at(2, 11, 30),
    allDay: false,
    location: "Raum 2.08",
    description: "Mit dem Kunden und dem Team: Ablauf, Räume und Technik klären.",
    calendarId: "primary",
    calendarTitle: "Primär",
    color: "#3e3557",
  },
  {
    id: "demo-event-5",
    title: "Zug nach Hamburg",
    start: at(4, 8, 14),
    end: at(4, 10, 2),
    allDay: false,
    location: "Karlsruhe Hauptbahnhof",
    calendarId: "family@example.com",
    calendarTitle: "Privat",
    color: "#8f5a2f",
  },
  {
    id: "demo-event-6",
    title: "Rechnungslauf Dezember",
    start: at(7, 15, 0),
    end: at(7, 16, 0),
    allDay: false,
    location: null,
    calendarId: "work@example.com",
    calendarTitle: "Arbeit",
    color: "#2f6f8f",
  },
  {
    id: "demo-event-7",
    title: "Abschlussreview Projekt",
    start: at(9, 11, 0),
    end: at(9, 12, 0),
    allDay: false,
    location: "Raum 1.02",
    calendarId: "primary",
    calendarTitle: "Primär",
    color: "#3e3557",
  },
  {
    id: "demo-event-8",
    title: "Urlaub in den Alpen",
    start: day(3),
    end: day(6),
    allDay: true,
    location: "Berchtesgaden",
    calendarId: "family@example.com",
    calendarTitle: "Privat",
    color: "#8f5a2f",
  },
  {
    id: "demo-event-9",
    title: "Feiertag",
    start: day(0),
    end: day(1),
    allDay: true,
    location: null,
    calendarId: "de.german#holiday@group.v.calendar.google.com",
    calendarTitle: "Feiertage in Deutschland",
    color: "#8f5a2f",
    eventType: "holiday",
  },
];

export const demoTaskLists: TaskList[] = [
  { id: "demo-list-projects", title: "Projekte", updated: at(0, 8, 45) },
  { id: "demo-list-private", title: "Privat", updated: at(-1, 19, 10) },
];

export const demoTasks: TaskItem[] = [
  {
    id: "demo-task-1",
    listId: "demo-list-projects",
    title: "Projekt Aurora: Zeitplan aktualisieren",
    notes: "Meilensteine mit Jonas abgleichen und im Projektordner ablegen.",
    due: day(0),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(0, 8, 30),
  },
  {
    id: "demo-task-2",
    listId: "demo-list-projects",
    title: "Folien für den Kundenabend fertigstellen",
    notes: "Folien 13 bis 20 ergänzen und die Zahlen gegenprüfen.",
    due: day(1),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(-1, 17, 5),
  },
  {
    id: "demo-task-3",
    listId: "demo-list-projects",
    title: "Serverrechnung freigeben",
    notes: "Rechnung 2026-1187 prüfen und an die Buchhaltung geben.",
    due: day(2),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(-1, 11, 20),
  },
  {
    id: "demo-task-4",
    listId: "demo-list-projects",
    title: "Protokoll vom Workshop versenden",
    notes: "Kurzfassung an alle Teilnehmerinnen und Teilnehmer schicken.",
    due: day(3),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(-2, 16, 0),
  },
  {
    id: "demo-task-5",
    listId: "demo-list-projects",
    title: "Reise nach Hamburg vorbereiten",
    notes: "Ticket und Hotelbestätigung ausdrucken.",
    due: day(4),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(-3, 9, 15),
  },
  {
    id: "demo-task-6",
    listId: "demo-list-projects",
    title: "Projektauftakt terminieren",
    notes: "Termin mit dem Kunden und dem Team abgestimmt.",
    due: day(-2),
    status: "completed",
    completed: at(-2, 14, 0),
    parent: null,
    updated: at(-2, 14, 0),
  },
  {
    id: "demo-task-7",
    listId: "demo-list-private",
    title: "Urlaubsantrag einreichen",
    notes: "Für den 23. bis 30. Dezember.",
    due: day(5),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(-1, 19, 0),
  },
  {
    id: "demo-task-8",
    listId: "demo-list-private",
    title: "Getränke für das Teamtreffen besorgen",
    notes: null,
    due: day(6),
    status: "needsAction",
    completed: null,
    parent: null,
    updated: at(-1, 19, 5),
  },
];

/* Beispielbild und PDF-Seiten für die Vorschau im Demo-Modus. Die Bilder
 * sind erfunden und dienen nur der Aufnahme. */
export const DEMO_IMAGE_PNG_BASE64 =
  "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";

export const DEMO_PDF_PAGES: string[] = [
  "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iIgIiICIiAiIgIiICIiAiIgIiICKywOOZk7UschkPhwulEUQHPKRr3W79eu/Xsei45CGFkrI69e3BLvTobGnOHw0QB9vTSCGinW8PfpwulsQBrWENeBI1xjJ7BwBJb+OlYScOukOQdXeIRVEWo7U0TXO5gN7PMAB12Pj27pooUU+rhr9qPxIYWlnOY2udKxoe4ejdkcx+7agva5j3Me0tc06LSNEFB+IrWxRpfIDL9Z1gyiyIX+IWhp9zm2AO371AqVZrkpirM55Axz+XYBIaCTrffoD0QcUXeOnYkqmyyMmESCLm2OryCQAO57Hsu9zD36cLpbEIDGODZOWRrjGT2DgCS0/fpBBRWU+Byddsjpa4BjZ4jmCVheGa3zcoO9fbrSh1G13WGC4+RkHUuMbdu7dh956IOKK0uUajsQ3JUhPGzzHgOjncHEnl5thwA/Ea6dFVoCIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgk0GVpJXC1ZdW93ccgYXAP2Nb111rfUfYrt+YgrRYpr7JyU9O345l07TWe7+jBcAT1BPbos2iDSZDI0WwX3U/Il1xvKQyOx4hBcHe9zu5QdjextfVvIUblnLxC22JluODwpnsfy7Zy7BABI7H09FmUUwaSC/j5sXTq2BS8WnztDrAsacC4u23wyPj6gdu/wpcra89krNo8u5pHP21paDs99EnX71FRUXv/BfNnynynW8x5jzHJyS9uTXLvk1zb/D7VVY62+hfr24uroZA/Xx13H49lHRBpL2Ux9K/jWYlxmpVLBtO20tLnF+9aPwa1o3964y2KFSvlTXu+afeAYxgjc0sHOHEv2AN9NdN91Qopg0cmUqO4ns3PG3XkrPja/ld1JgLQNa336Kkx8Vaa7FHdseXrud+kl5S7lH3Dqo6Ki64gnhnbE2pdquqQe5BVhEu2A93EuY0En1O9/gqVEQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEVp82s/+xMn/ACkn5J82s/8AsTJ/ykn5KbBVorT5tZ/9iZP+Uk/JPm1n/wBiZP8AlJPyTYKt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bZDmAkga7d3FfNLFVKUhkgbKX8vKHSzvkLR8BzE6HQdlNRAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERBXcQ5T5FwtrI+D43l2c3h83LzdQO+jrv8ABYet7T71qCSxW4VszQR/4ksU7nNZ69SI9Baf2hf+TMr/APRH/uC814C41o8MYi5Ws1rE08sviRiMN5fogaJJ2O3wK68OMvHc0ej8H8ZUeKBKyCKSvZhAc+F5B934gjuFpV5X7GsPKLFvNPki8N8ZgZGx4J2XAkkDt2GgfivjivivJZHit2Cx2TjxVSKQxyWXyCPqB7xLvT1AAI3+Kl4byyD1dF44/iPJcI5qs0cRx5/HygGXUokIG9EdyWn1HXqtJ7TeL7eFZVo4l4ZYss8R02tlrN6HLv1PXr9in13ZBv1hOO+M8jw7nKdGlDUfFPE17jMxxcCXEdNOHwXHH8J8XRshtycVziz0c+u8uewfEbJI/pWe9sjnN4mx7mDbhVaQPiedyvDjO2fo9iReR8ZR8WcPV6mXscRTSSTSBr4IttZG7ROg3fK4dD6LU53MWrXsyfloZX17UlaN5fC4tLXFzQdEdR6qdPwbNF5DwpW4r4l4fsSxcRWK8MEjhGXPc6SV+gSC/ew3t+89Fc+yTiPIZZt2jkrD7Bga18ckh27R2CCfX0/1S8Ml9/B6Ki8s9kOVyWQy19l/IW7LGQAtbPO54B5u4BKSZXIj2uiiMhb8n44Hl/Gd4evC3rl3run13bB6mi8p9rOXyeP4hox4+/agYawcY4ZnMa487u4B6rjxlHxZw9XqZexxFNJJNIGvgi21kbtE6Dd8rh0Pok+Pc9/R64i894p40t0+CcXdq8sd7IsHvgdI9D3yB9+tfeqpmP4uqcIyZ4cRWJDNWMrq0jnOLY3D6TXE+64A76Afek4f+j1dF537LMpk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BERAREQEREBERAREQUnFeOnydSlDAx7gy/BJLySeG5sbXbcQ7YIIHwO/guOW4bhOItw4yP8A4qZ8UpfPK55mMbw4Nc9xJ1019m1oUTRmZqVzLZN1y5i/Bgjoy1vLzTM5rBkLdglhIDdN79+vYLnVpZYsvV2xXI6LqT444Ls8cj/FPRvK5pJ5db+kfh9q1SK6MvSo38ddxVk0ZJ2sxbKkzIpI+aJ4LTs8zgCOh7E9lykw2Qb4tiOuHyQ5p12OEvaPGjLOXod6B6kjeuy1qJox2UxOSykOatGkYJLcMEENV8jC5wY8uLnEEt/zEDqegV3apzv4mx9xke68VWeOR+x0c50ZaNd/8p/crZE0ERFAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQFGyUT5sdaiiHM+SF7WjetkggKSiDC43BWIq2FjqYAYy9VdD5q9uFvO1oHiD9G4ufzdR1Hrsr7mwOTjbk6HNkJal6eaT/h5KzYy2Q7IeXsLweutjm7bGuy26K9qKGerbqcQVb0NWW3B5I1X+G9gew84IceYt2Nb7dfsX5haGQpcImnGG18gI5vD5iCGvc5xaTrY9QVfopoxlDF5J2cxFmSlfijrtlFmW3kPGJc6MgFrecgDfqAD26BQbHm6mDw2FkpsPgZCvE2y2Zjmyhko6sAPNzaGyCBrr1XoKisx1GO265HSrNtO+lO2JoefvdravYSkRFAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEVPxLSdfrVomyV/dsBxr2XER2dNd7jtfxdj9HsqaXLyVsXDXxdN1V/wAomnKyu+N4jIaXHwy8tZ16Ab0ASem+huDYospLksvFwzkJXvdDbgsNihlmET38pczq9sZLQfeI0NdAD02pV+zZwElW1fyU1mi5z2WHTRxjwyW8zSOVo6baR139MJg0KLIWcnmWRYas8WPMXYpZ5nV2wiRpHKWxt8QhvQP0e5PL95XeW/lpMLiiZhVuWLogleGxye5t430Lm8xDQehOj0TBqF8TSthjdI8PLR3DGFx/cASVlc9ZymOljhrZad3JXMrnyxREyHxY26OmAa049tei+7N3IDhmxabkJW2adqWLxBHH+ma2YsHMC3XbX0ddUwapFnuJMhegyGPo0m2A2w2V731hD4nu8umt8Uhv+Yk9z06DuRWStyF+fh2e5fsVJ32JoiIfAcAWslAd9F45nADY2QNnQBG0wbRFls3kcpHlzj6Rt8sVNs3iQivzSOLnDbvFc0co5RvlG+vcdN6DGzTWMdVnssYyaSFj5GscHNa4gEgEEgjfrtTBJRY7N1MfPnszNkWRDwMXC6Od3R0J5purXd2noO3wXN+WzchpVWttMmGLhsSOgbBzOldsO5vFcPdBb15evXuOm7g2qLNZCxkbVPHNqXpquUtQNd4FfwXxs6Aue4ua7bW710PXoB32oOQy2aZeyEVQWH/J/htZryzY5dsa4ulL3BwBJI20ADXr1AYNmuMNqCaxPBE/mlrkNlbojlJAI+/oR2WNy2Vy8VrIOgyLo44TZ5I/BjIb4UTHt6lu+pJB69j00eq/Ll21Vu8RX6l4RPrCvKKvI0iYmNvuu2N9ew5ddfinUblFjsrmMwMnk2UY5+Wi5gjY012xP2xriZDI4OAOyNt0Br1OwrO66/a4k8jBkZalZtITOEUcbnlxeR3c0gdB8EwXyL8aCGgElxA7n1Walo1bXEML8XC1k1Wcy3bre52D+h5v829gkdmgD7FINMiwDAfNx3eWP5ROcMLpvEPi8nilpj1r6Ai0e/269Vcy0atriGF+LhayarOZbt1vc7B/Q83+bewSOzQB9iuDTIsHQlliyb8laipyyvzD6fvB3mGNLy1vK7fRobo8mtEbO+q3ilmAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIvxzWvaWvaHNcNEEbBCD9RZ7hWrXrvz1aCvFFXGSc0RMYGsAMMWxodFCoMrY7E8Wtgb5SvDZmI8qwAxjy8Z20DQ36q4Ncix3CcPlMy2F9evVdLjmSCOpJzsl04AyPOhp/UfHfX3irLiq3HPwzJNVsNfWkliZJNDJseEZWtk04fZzA/imei/RYC2DTrZ2rXbHVpNkpCWOtITHFzvAlDToa9zlJ6DuSrvhiMVsvl6sEUUFaMQOEMDuaOOQtdzBvQegYT0HdMGkRUPHLebhe43ka/bohyv7O/SN6Hv0VblaAoYGZxxOMxoNyo53kX7DgJ2dXHw2dvx9UkGwRee8Qwi3xd4bata4HWqzTDYdqNxENg6ceV3xB7H0Wj4Mb4eNsQu/RyRW5WvrD6NY72GN+LdEEHpsO7Dslngv0RFAREQEREBERAREQEREBERAREQEREHG1Wr3ITDbginid3jlYHNP4FfAoUxT8mKlcVda8Dwm8mv+3WlJRBHZRpx1RVjqQNrDtC2MBg67+j279V92a0FuF0FuCKeF2uaOVgc06OxsH7V1RBwt06t2LwbtaGxFvfJNGHt39xX75Wv4cUfgRckJBibyDTCOxA9PwXZEHGarXndzT14pHcvLt7ATrYOuvpsA/gFwtYfGW2tbbx1OdrXOe0SwNcA5x24jY7k9T8VNRBDOKxxpNpGhUNRh22Awt8Np3vo3Wu5P719z4+lYqtq2KdeWs3XLC+JrmDXb3SNKSiCLZxtG0yKO1SrTMi/w2yRNcGfcCOikgAAADQHYL9RBEsYvH2bTLVmhVlsMADZpIWue0DqNEjYX1coU7wYLtSvYDDtnjRNfyn7NjopKIIV3EYy+9r72Op2XMbytdNA15aPgNjsvqTGUJZIZJKNZ8kAAic6FpMYHYNOun4KWiCO+jTkLy+pA7n5ubmjB5uYadv47AAPxAXw/GY+Sw2zJRqunaQ5sroWlwIAAIOt9gB+ClogjT4+lZnjsWKdeWaP/Dkkia5zPuJGwu3gxeMZvDZ4pbyeJyjm5d71v4bX2iAq8YTENt+bbi6Is8/ieMK7Ofm3vm5tb3v1VgiCOKFMXDdFSDzZHL4/hjxNfDm1tRxhMQ235tuLoizz+J4wrs5+be+bm1ve/VWCII3yfS8553ydfzeteP4TfE12+lrakoiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiIC/HAOBa4AgjRB9V+ogg08Ni6L3SUsbSrve0sc6Guxhc0+hIHboOiU8Ni6EjpKONp1nubyOdDA1hLfgSB26BTkTRFq42lSbIKNSCqZPpGCJrCT8TodV80MbVoYyHHQxh1aKPw+V+jzD138d9d/epiII9ehTrVnVa9SCKu7e4o4w1h336AaX7UqVqUPg0q8NeLe+SFgY3f3Bd0QcrNeC3A+C1DHNC/o6OVgc133g9Co9XEYynHNHUx1OBkwAlbFA1okHXo4Ade57/FTUQRYMbQrMjZXo1omRv8SNscLWhjtEcw0Oh0SN/auzIYo5ZJWRMbJLrxHtaAX6Ghs+uguiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiII919tkINGCCaXm6tnmMTdfHYa7r26aVbh86blVs96COs2aya9Z0UrpWzkA+8DyN0Dp2iR11v1C7cR1b93GmtjvB3K8Nm8SV0e4v8AMGuDXaJ7b12J9VFs0clZpVQ2rQrTUrDJYIWWHOjc1oI5S7wwW9CdaB7KifLmKEMM0z5zyQzeA7Ubi7xOnugAbceo7Ar8kzNFlaOwXylkhIa1leRz+nfbA3mGvXY6Kthw90Y+4yzHTmnnumy1niPa1u9aAeBzNcNfSA/36cpMPm3VqrH3BKGOlMkIuzRdHEcg8Vo53co2Out7+xMgm5TiOpRqU7UTJrUVuSNrHQxSPHK5wG9taevXo09T2CmT5WtBWisPjuGOX6IZSmc4f9zQ0ub+ICqYMFcg4YqY8SwPt1bDJ2lzncjy2Xn0SQSNjpvr+Kk5qtlr9GvDFDTAe7/jITae0Pb/AMjXiMnR9fdHTp6p4JJzuOFKrcE0jorX+AGQSOfJ030YG83br2X7bzePqNrGaZxNppdA2OF73SAaJ0Ggn1HT8lHyNG3bp1SKdQWIt+421JH4fTXuStaHDp6cvVVtqHJ1slw7GJILd6KvYEjpnFjZDpgPvAEj79HevtTILuTN46OrXs+Y547P+CIo3SOk+OmtBd09enT1XObL0XiiWWpmstSDwZIoXOZIf+VzuUhu/gSD0VO/hey2vj3slbJZrCfxGNtS1mu8V4e7lfH7w0RoAggj8F1nw+ShpY+pj61EsrWBZeZbkuy/nc4tBLHk75vpE999EyC7v5Snj3xssyO8SQEsjjidI8gdzytBOhsde3VVdvPw0s45lmw4UjQZO0Mhc/qXu2/3QSBoDZPQLvZp5EZKDJ1GVXTmt4E8Esrg0debbXhpPQ77tG+nZLGLsz3rNlz4f02OFbpse/txJ/7feH2p4JN3NY+kWCec7ezxAI43SHk/5jyg6b9p6JezNCj5bzE53ZBMAijdIZNAH3Q0HfQgqkn4atCStNE5srxRiqzMF6euAWb94GP6Q949CPxGyrOPEOhtYZ0PhNgx8D4i0F3q1rRy72ddPU7+9PBaQStnhZKwPDXjYEjHMd+LXAEfiFSvz8nzglxUbKDTG6MbnveHI8OAJLI+Q82t/Efgr5Umdx+RyrHUg2m2m+RjvHLneLGGkE6brROx0PMNfBSDnkeInU7FzkpeLToOY23P4vKWFwB91uve0HAnqO/Tav1lstw3ZuWsgyLyhq5BzXSSyb8WD3WseGDRB5msHqNfatSrcFQctZmyNmtj6LbEdRzWWJXz8nvEB3KwaPMQCO5A691Ev8ST07OR/wCAifTx8kbJZfMkSO52td7rOTR+l25uulHzfDlu5HlatdtKSrknCRxsE81eXkDC9oDSHdGgjq3R31XHKcMW7eSyliKrjS+2+N0F6R7hPV5Y2t20BncFpI94KzBsEX4BoAE7PxX6sgiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiIC+JXOZE9zIzI9rSWsBALj8Nnovtc7PjCvKaojM/IfDEhIaXa6bI662gqYcvdNuxRmxrBdjhbNGyOzzMe1zi3q4tHKQQd9D07bUjE5KS7NcrWa7YLNR7WyNZJ4jDzNDgQ7Q9D6gKspUs/Vo3C2HHfKc4Djafae8PfvXUeEOVoG9Ab/wBSVYYKrYoU5I7VaGM7L3PisOnfM4/Sc4ljep+zfw6aAVokZjINxePktujdKWlrWRtOi97nBrR+JIVa/iJ1evf89S8O5TdE0wRS84kMh1HyuIHc9Oo6aK/X1shm+FoRebFVyL/DnDeUhsb2vD2ggnfoAfxUT5t2ZquQe/ylW1O6B0EVfboovBdzsG9Anbid9B3SZ/0W+KyUtuxbqW6za9uqWF7GS+I0tcNtcHaHwI7DsvvO5B2Kxc1xkImdGWgRl/ICXODe+jrv8FFwWLmpWbluzHWhksCNjYKpJjjYwHQBIGyS5x7DuuvE2OlyuEs0oBEZJOTQmJDDpwJB0D3A+BTzRzflL9WelFkKNaM27IgYYLTpNe495J3G3/kA19v2dY1jiKcTGCrRjkmORNFolsFjTqLxOYkMOvhrR+9cRg7LWwSVMTiMdNVstsMjrSnkn9x7CHkRN5ej+h05fLuGZbXgOyLKcwfk3XbMDgXx8piLA0bHva909QPVXwXOFyXypWlkdD4MkMz4JGB/O3madHld02Pt0FYKswmPlxcdioHMNJspdUaCdxsPUsPTsHb117a+Cs1mgiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAi+XuDGOedkNGzygk/uHUoxwexr2ggOAI5mkH8QeoQfSIuMlqCK1DWe/U04cY26PvBut9e3qEHZERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREFXxG6i3Gl2RpRXRzgQ1pI2v8SU9GgA+p339BtUbIXcH1Kb444f+Kll8zDAwMY+dzC5jW9PdALOQf8AcN9VqLtGnkIhFfqQWYmu5gyeMPAPbej69T+9cq+IxlWPw62Opwx+IJOWOBrRzjs7QHcehVlFLXyVzK4vLXoLUtRkQHgBjWFzHNjDng8zSD7xLT0/y9NLtbs5KXGYqStO5r5ow+x4PhCZ45N+4JPd7kb+zsrWfF46xXNexQqywGQymN8LXN5zvbtEa2dnr9pXw3CYltU1G4ukKxfzmEV2cnN23y61vp3TYKubKzW4MJHUumGPIc3Nb8Jod7rd8oa7bQ4n7D2Ol8ZGGxNmMJFFkXCTw7IdajYwuOuTsCC3foenx6D0v56VWxW8rPWhlrgAeE+MOZoduh6L9ZVrR+F4deJvgtLYuVgHhg9w34DoO3wTRkjm8pPVw0MfjmWyyYzS1Wwh7jG4NAaJSGDeyT3PToO5EmG7l7jsNXktGnJYbZ8d0bYnuPhkBpH0mg+pA2Bsj7tBLjqM1YVZqVaSuDsQviaWA9961r1K6Mq12GIsgiaYWlsRDAOQHuG/AdB2+CbBnGX8rcw2MlisESvdILBgEQlkDNt2wSe73AJ+/okeee/xZWXAa/yR5mN74wzbwXAu1+A6dlfzY2hPWbWmpVpK7TzCJ8LSwHvvRGvUpPjaFgQixSrSiEaiEkTXeH/27HT8E2DKfKWWsWabWZJ8LJGU2vDYYzsyseXO6tPXbRr0+wrlVy+XvOouGRdCJo6jXtZDGQTI2TncNtPXbQR6fYVsm0qjS0tqwAt5eUiMdOXYbr7tnXw2vxlClHy+HUrt5OXl5Ymjl5d8uunps6+GymwZBudzF1tKOHzAecZFZc+s2v8ApJHbBJ8VwHKOXs3r17jpvX42aaxjqs9ljGTSQsfI1jg5rXEAkAgkEb9dr5mxePnhihnoVZIof8Jj4Wlsf/aCOn4KUAAAANAdglo/URFAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQF+Oa17S17Q5rhogjYIX6vxwDgWuAII0QfVBmMEYsTX4kdTpbjr33ujrVo+/6GI8rWgepVLTtyxP4pkrm27ISY1kxkfVlj/SBsvbmaNAbAaD3A6b0VtaWHxmPlMtDHU6sjm8pfBA1hI762B26BSWwxNlfM2JglkAD3ho5nAb0CfXWz+8q6Mrw7FBVz8cOPZFHWlxviyCGTmDzztEcjug95wL99+3cqfxVbjn4Zkmq2GvrSSxMkmhk2PCMrWyacPs5gfxVtWx9OmyRtGtDV8U7eYI2s2fidDqfvXxQxtWhjIcdDGHVoo/D5X6PMPXfx31396b7oxlsGnWztWu2OrSbJSEsdaQmOLneBKGnQ17nKT0HclXfDEYrZfL1YIooK0YgcIYHc0ccha7mDeg9AwnoO6vK9CnWrOq16kEVd29xRxhrDvv0A0v2pUrUofBpV4a8W98kLAxu/uCWio45bzcL3G8jX7dEOV/Z36RvQ9+ircrQFDAzOOJxmNBuVHO8i/YcBOzq4+Gzt+PqtXZrwW4HwWoY5oX9HRysDmu+8HoVHq4jGU45o6mOpwMmAErYoGtEg69HADr3Pf4pKMVxDCLfF3htq1rgdarNMNh2o3EQ2Dpx5XfEHsfRaPgxvh42xC79HJFbla+sPo1jvYY34t0QQemw7sOytYMbQrMjZXo1omRv8SNscLWhjtEcw0Oh0SN/auzIYo5ZJWRMbJLrxHtaAX6Ghs+uglvg6IiKAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICKDkch5Kxj4vC5/OWfA3za5Pce/fbr9DWvtUI8S0oDb89zQNgtPrtLWukL+WMPLtNb06E/u7pgu0VY3PYx1N9ttgmJkgiOon8xeQCAG62dhwI0DsHYX3JmaLK0dgvlLJCQ1rK8jn9O+2BvMNeux0TKLBFS5TiOpRqU7UTJrUVuSNrHQxSPHK5wG9taevXo09T2CmT5WtBWisPjuGOX6IZSmc4f9zQ0ub+ICZRORVpzuOFKrcE0jorX+AGQSOfJ030YG83br2XHL8QV8bWqTiKedlmWNjTFDI4BrnAb21p69ejTonsEyi4RQJ8xSrwQTTOmb4+/Cj8vJ4rtd/0fLzdPuX7DmKEwJish4EHmCQ0/4eyN9viD079EwTkVbYzuNrMhfJO4iaLxmBkT3nw/+YhoJa37ToL6vZmhR8t5ic7sgmARRukMmgD7oaDvoQUwWCLnBK2eFkrA8NeNgSMcx34tcAR+IVfmclYxr6jmVYpq81iKB7zOWvYXvDQQ3lId333CC0RU2UzU9W3PXp0W2TWrCzOXTeHphLgA3oeZ3uO76H2qzqWI7dWGzCSYpo2yMJ9QRsf7pg7IqODiKF2Vs07DYoI4Q/cjphzN5SBt7SByh29tOzsD0V2CCAR1BTB+oiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIviVzmRPcyMyPa0lrAQC4/DZ6IPtFnp+JJKDrUWTotinhhZKxsM/iCQPfyNGyG6PNodRr7eiscLkTkqzpiKvR3LuraE7D/APuAHX4jX70wWCKHl8hHi8fLclaXhnK1rGkAuc4hrRs9tkhVzeIQMNNkJIq8pY9sbGU7TZmyPcQ1rebQ0duAPTp9qYL1FW4rJS27FupbrNr26pYXsZL4jS1w21wdofAjsOy+87kHYrFzXGQiZ0ZaBGX8gJc4N76Ou/wTBPRU78pfqz0oshRrRm3ZEDDBadJr3HvJO42/8gGvt+zrGscRTiYwVaMckxyJotEtgsadReJzEhh18NaP3plGhRV+FyXypWlkdD4MkMz4JGB/O3madHld02Pt0FYICIiAiIgIiICIiAiIgIiICIiAiIgrM3RsWxSmpmLx6dkTsZKS1r/dc0gkAkdHnro9lUu4duysfJJJWE81ixPI1rnFrTJCY2gHWzrps6Hr0WpRNGcZgrMdW0xzKs7pJYZGNfI9muSJjNh7Rtp20kEA9Fzkw+bdWqsfcEoY6UyQi7NF0cRyDxWjndyjY663v7Fp0V0ZuDBXIOGKmPEsD7dWwydpc53I8tl59EkEjY6b6/ipOarZa/RrwxQ0wHu/4yE2ntD2/wDI14jJ0fX3R06equ0TRTZGjbt06pFOoLEW/cbakj8Ppr3JWtDh09OXqvmzjL82CqVn2I579eSGUySba2RzHh2iQCRvWt6+1XaKaM/mMPcyMtG9ysZarxyMfBHemiaQ/lPSVgDunKO7dHfboCoo4fv1GEY4VG+NTkrytlmlPhuc9z+YE8xf1ed7I336dlqkV0ZSfhq0JK00TmyPFGKrKwXp64BZv3gY/pD3j0I/EdVZx4h0NrDOh8JsGPgfEWgu9WtaOXezrp6nf3q4RNoKm4lp5G9FVjx8VVwisxWHunndH/hvDg0AMd31rfp8CrlFIM9n8NZyjY3sr1G2HweFK91iVvJvuNNA8VoJPuu0P3q6oVWUaNepESY4ImxNJ76aAB/su6Joos/hJbro56LtWGvJJksSRke6QOVzdlujo8oAB11V1C17IY2yv8R7WgOfrXMddTpfaJoIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiIC52fGFeU1RGZ+Q+GJCQ0u102R11tdEQZP5AyNzFW6uRhpC1YcyZ9oWHS+LIxwc1rmmNvKzprQJ0D6nZVriaNqtcyGQvNgjksiMeDWc57WhgPXZAJJ38PQBW6K6M/NTvcQcJxxZKOGC9MGTGMsPI1zXh7WuBJPoAfxXGbAXbkWSmndVr27Lq74mQuc+NjoXczSSQ0nZ6Hp2A7rTImimwWLmpWbluzHWhksCNjYKpJjjYwHQBIGyS5x7DuuvE2OlyuEs0oBEZJOTQmJDDpwJB0D3A+BVoim+6MwMHZa2CSpicRjpqtlthkdaU8k/uPYQ8iJvL0f0OnL5dwzLa8B2RZTmD8m67ZgcC+PlMRYGjY97XunqB6rUortFZhMfLi47FQOYaTZS6o0E7jYepYenYO3rr218FZoigIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiAiIgIiICIiDjYkmj5fBg8Xe9++G6/euPmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94J5i59R/vBTETRD8xc+o/wB4J5i59R/vBTETRD8xc+o/3gnmLn1H+8FMRNEPzFz6j/eCeYufUf7wUxE0Q/MXPqP94KUwuLGlzeVxHVu96K+kQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREETK5GvicdPfuO5YIG8ziO5+AH2k6C85ocT8ZcXWpvm9HWo1IjoySNDgPgCSDs/cFfe1pkruDZjHvlbNGZNf8u9f7kLj7I3xv4PcyAtEzZ5A/7HHWifw0unGScewY93H1DKVI8o6nfpSStZNLC0bjaT36Bp/HRC2000UEbpZ5GRxt6ue9wAH4leSZPiDjPBcRU8Xk8xBKZXRud4MMZaWudrWywH0Kje1TKPscWx467JM3HVRGXMi7nmALnAHoXaOhv4K9LbB63TyuOvPMdLIVLDx3bDM15H4AqTLIyGN0kr2sY0bc5x0APtK/n/O3+HmPqWOE4MhRtQu290zh1+BB5iQf9Fu+N4stxNwPiLlGGSZzmtlswwjZcS3uB6gHfT7VL8eYNxDnMRYk8ODKUZZN65WWGOP7gVMnsQ1ozJYmjijHd0jg0D8SvD4ZuEY4oq2Z4dyVGblDXzsmcST6nldof6LYe0LJ8NChiRkIrF8GPxa0UMnIHMIADnHuB06a+1L8fuDa1s1ircoiq5OlNKezIrDHH9wKlWbMFSB09qaOCFn0pJXhrW+nUnovAOJIoGVYJ6nC97DDnGp5ZpHsk6bAHM0dem+h9CvRs3bmv+yE2bDi+Z9WLnce7iHtGz+5L8eYNf8ALeJ8sLPypR8uXFol8wzkLh6b3ra7SZClHVFuS5XZWPaZ0rQw/wD7t6XkXB3CuPyvBeTyV4SSTxCUV9SECLlYDsAdDsn1+C+PZhw9U4jbdZljLNVqcvhQCVzWh797d0Pf3QreHGb7+D2GC9UsVjZr2oJa7QSZWSBzAB36josHF7Q5HcanFvlxgxHiFvm+b0DCQefm5e/TsqL2UN5eI8xiXuc+nJWkD2E65uV4bvp9jj+9QIMDjH+1A4V1beP8ZzfB8R3YRk/S3vv9qs4SWyj0fjTLRycFZK7h8g1xjDQ2epPvlPO3YDmnodH/AFVd7Nc0PmobWbyg5jae0TXLHXWm9NuK68YYehg/Z9lauLg8CA8ry3nc73i9gJ24k+gWZ9m3CGKz+BsWsq2SZwmdFE1srmiLQB2NHud+vwCknHpR6vXsQ2YWzVpo5onfRfG4OafuIXC7k6FAgXr1asXdhNM1m/3leR+zzJWcJmM3RieZoIa88gYexfH2d+I6fu+CocLkcLPkLd3jCO/ekl0WCEjqT3LjzNPTpoDon1ej+gK9iC1EJa00c0Tuz43BwP4hYHP+0GWjxXWx1GTGzY97o2y2C4u5Nu073g7Q0PiOiy/s9y8dPjgVcU6cYu69zRFNrmA0S0kAkbBGt/Bc+L8JjqftBpY6tX5Kk8kHiR87jzc79O6k7G1Zwk5ZR7BFmsTNXlsRZOk+CHXiytsMLY99uY70N/av0ZnFmp5sZKka3Ny+N5hnJzfDm3rayfFvD2KwHA+abiavlxM2MyfpHv5tPGvpE/Eqg9m3CePz2Cks5gSzxsndHBCJHNbH0aS7oR1Ox+4LE48c0eoTX6cEDZ57deOF4BbI+Voa4H1BJ0vinlsbefyUshUsPH+WGdrz/oV53x9Pw1TyNGhbx9vJW61ZkMcDJixob/l2R1Lj9ixGfPkblS1RwN3AvbtzPGle7nII6tLmg9Px7ha4/HsH9DOIa0ucQABsk+ihRZnFTCUw5KlIIWl0hZYYeQDuT16BYT2s5ay3hrGQxOLG3vfm5emwGg8v3bd/oocvBGKh9noykRkbkPJCyZxIeu27LNb1rRIWZwmbR6ZRyFLIMc+hcr2mNOnOgla8A/A6Kkrzj2J/+D5H/wBQP/avR1nlMuAiIoCIiAiIgIiICIiAiIgIiICIiAiIgIiICIiDzPjPL8b4llm/49WnQbZMcIYxj3vaSeUnYd6D7PuWt4DyNvLcKUb2Ql8WzL4nO/lDd6kcB0AA7AKn9sH/AJQ//wBmP/Yqb7L/APyNjP8A+X/+166XLw0QuOOMrWLyEGFwcDZ8nPy9XDYZzdhr1J79egC506/tFgmhms3MdZiLh4kGmghu+vUNHXX2rD8W17Fr2nTVWzvglsWYomytJBaHNaAR+BUni7EzcAZTH2sJkbJ8cOcRK4EktI2DrQIPMOhC3OMySD0rjTiaLhjFCyYxLYldyQRE6Dj6k/YPyWYx7vaPlKseRit0K0UoD468jGglp7f5SR+J2qj2xTSWosDZLS2OWB7w34E8hI/1Cj5jhJ1Dg6txMzKW3ZAxxSvJf00/Wg099jmHXfopx4ycZ/R63iXXX42u7KMjZdLP0zY/oh32dSpazPs6y9nNcLwWLri+dj3ROkPd+ux+/RC0NkPNeURf4nIeXXx10XKzLg88vcX53PZ+bEcHshYyDfPakAO9HRd12AN9B0JKvuHIuMq2REefsUrdNzDuWEAOa709G/7FeV+z/BDiLLz4+e3PXrCEyyiF2i/RAA69O7vUFXvDs9zhT2h/IENuWei+URFjz0Ic0Fp12BGxsj7V25cZ+QaHjLjLIw56Lh7hxkZuvLWvleAeVzuoAB6dB1JO1Al4r4m4TzVepxW+vcqzgOMsLQC1u9EggDt6ghVVMGP2zO8foTck1v7WHl/3Cm+3At8bDtH0g2Yn7ts1/wDKSTZxwerNcHNDmkEEbBHqsv7R8tewvDht4yfwZ/HY3n5Gu6He+jgQrvBtezCY9su/EFaMO38eUbWW9r//AJQP/qY//lcuM/1IKbh6X2g5/Fx5GnnaTIZHOAbLEwO6HR7RFbKg3N0OGrb83chsZCNkj2zQtHKAG7b05QOn3LA8E8KZbK8PQW6fFN3Hwue8CvEH8rdOIJ6PHfv2XoEWOs43hKxStXpchOyvNuxLvmfvmI3sk9N67+i3zzcGY9lnEuXz1nIMy1vx2wsYWDwmN0STv6IHwUb2hcVZrD8U1qWNu+DXfDG5zPCY7ZLnA9SCewCg+xEjzuVG+pjj6fi5RPat73HNNrep8CIa+3nctZPswaz2pZ/KYGnQkxNrwHSyPa8+G12wANfSBVBYynH1Lh6HiCTKVZ6T2MkLBEzma1xAGxyD1I7FTfbd/wCH4v8A+s//AGCzOXyfFDeCaVO5Rhhw0kcbWWIxzOe0aLeY8x12HoE4T/MHp/AvET+JcELk8TY545DFKGfRLgAdj8CFoll/ZvBjYOFa/wAkzPmje4vle9vK7xOgII9NaA18Nd1qFx5ZtwERFAREQEREHG5Vgu1ZatqMSQStLHsd2IK88Z7P83hLsk/CmcbAyTvHYBHT0B0CHffpekorOVg82b7P85kszBk+Is1BLLC5p/Qx72GnYHZoH7ldcZcFDPW4MlQtmlkoAOWTR07R2N66gg+q16K97ujADAcfzDwrPE1aOLtzRM97X8AP+qv87iMxaxlKHFZl1W3WA55nAkTabr3u/r167WgRO1HmmS4K4uz3hV89naclWN/MPDZ1B7b0Gt2fvKn8W+z35UqY5uKtNhnoQNrt8bensHYkjsd79PVbxFfso8yzXA3FWboRDJ52tZsRPHJG7bY2t0dnYbsu7dx8eq0Njhq7L7Phw82Wv5sQsZzlzvD2Hh3fW+w+C1iKd6Mlwpwzdw/CNzEWpa7rE/i8ro3OLBzNAGyQD/ouPs54Uv8AC7L7chNWkNgxlngOcdcvNve2j4hbNEvK3f6MJwXwZkcDxNdydyao+CeORjWxPcXAue1w3toHYfFcOI+BstNxQ7PcP5CvXncQ/U2xyO5eU600ggj4j1XoSJ3u6MpcwmdyfBVrFZS5Vnycx6TD3Y9B4I7NHoPgs9ieBuK8LjpI8Vna9eaZx8WIbMZGuhDi3Yd9w+HVemIk52eDG8DcDs4dFixemZauWGeG4tB5GsPcDfU76bP2KrHAebwl+efhDNR1oZj1isDsPQdnB2tnRI2vRkTvd0ZPh/C8UQZSO5ns82zExrh5eFumuJGtno0dPuUHjjgi7m8vXy2JuQwWomtaRNsDbTtrgQD16/D0W6RO93RjJcDxPkeFMnjM1kadm5YLPAkaOVjWggkHTB8PgVP4CwFrhzBuo3pIZJTO6TcLiW6IHxA+C0iKXlcwYPjDga7lM7Hm8Jeir3G8hcJtgBzezgQD6AdNeiqs/wCz7ibNeXnu5qratNDg/wAXbGMHTQaGt6+uzoei9RRanycoMnxphaFzhKKDLW21PKiPks6Lmsf0b19dHev9fRefXWWaXDU1G3xjQsUGMPgU6UgkfI7/ACtJ0CG70e5HRezXqdbIVX1bsDJ4JPpRvGweux/qqGPgLheOUSNxMZcDvTpHuH7i7SvHnJPRRexetLFgLc8jC1k1n9GSPpANAJH2b6fgvQl8QxRwRNihjbHGwaaxg0Gj4AL7WOV26CIigIiICIiAiIgIiICIiAiIgIiICIiAiIgIiIPO+KeFuMs9JZryZXHuxrrBkgheOUtbs8oJEe9gH4lSOEeHeL8HLTq2MpQdiIHO568Y24g7PQmMH6R33W8Ra73MGO414IGftQ5LH2hUyMIADyDyv0djeuoI+KqRwDmszkoLPF2XitRQDQjgB94fD6LQN+p0SvR0Sc7JgouLOGavEmKFKV3gvjPNBK1u/DOtdvUa9FjX8B8VWqMOIu56scVERysaCXADt05RvXwLtL09EnOwY/iSjT4b9nN2jX34LIPDBd9J7nnWz9pJ2uPskxljH8MGWy3l83MZo2nvyaABP36392lr7dOrehMN2tDYiJ2Y5ow9u/uK7Na1jQ1oDWgaAA0AE7f5wef5LgLI1M7Jl+E8lFSllLi6OUe63fcDodgn0I6KTwrwNPQzL85nbzbuQJJbyA8rXEaLtnWzroOgA/23CJ3uYMZxjwQ7M5GLL4m2KeSj5fecDyvLfonY6gj49ewVdW4CyuUzEOQ4vykVwQ6DYoR0cAdgHoAB8dDqvRESc7JgLO8d4K1xFgTQpSQsl8Zr9zOIbob+APxWiRZly6PNcTwtx7h6TKWOzWMhrsJLWcvNok7PUxErZ8NV81Bjnx8R24LdsyEh8LQG8mhofRb679PVW6LV5WjzeT2fZbEZaW9wjloqok2PDnB90E75ezg4feF3w/AF2TPMzXE+SZcsMeHhkQOnOHbZIHQa7AL0FFfs5DIe0Xhe9xPVpRUJa8boHuc7x3OAIIHbQKsa/D7ZODosDkSxxFUQvczqA4Do4b12Oj+CvkWe1zBiPZ7wvmuGJrUV2xTlpTgODYpHlzXj10WgdR36+gW3REt27QREUBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQEREBERAREQcbVutTYH27EMDCdB0rw0E/DquVbJ4+3L4VW9Vmk1vkjma46+4FfWQuw4+pJasu1Gwencn0A+JKrKFd8MdnNZd3hWXxE6HXy0QG+Ufb6n4lXBeL4iljmjEkMjZGHs5h2D+KoaWQuMylOCU3HwW2v5TbZC07DeYFvJo/gR6qJjJLlLBU7jLZMfmQw1/DbyljpeXvre+u9719iYNS2WN0j42yNL2a52g9W77bHovtZm9ZmqWs7PXfySNFbTtA630Pf7CraazK3PVqrX/on1pZHM0OpDmAH4+pTBYIsxWu5JuJq5Oa6ZC6y2N0PhMDSwy8ncDe+u9719iXruRdi8pkYL3gGtJKyOHw2FoDDy7OxvmOt99duhTBp0VLkp70dhj/EsRUhCHGStE2Q8+zvmBBOta7D4rhdntWZoIcVlZ3T2GNk9yOIxRR6HvnbCevoN9T9gTBfNljdI+NsjS9mudoPVu+2x6L7VG+6+pazs3I1/loI5AAwAuIY49SBs9vwXHH5C6bFIult2RP0na+i+NkW2khzXcg6bAHUnumC/iljmjEkMjZGHs5h2D+KTSxwROlnkZHG0bc97gAB9pKpuHY5n4ei6GfwmMlkMjeQO8RvM7pv066O/sV4pRwq3KtxpdUswztHcxSBwH7khuVZ5XxQWYZJWfTYyQEt+8Dss7fktx5G7NPEyC0cZL5cQPLw/XUkuIB2DrXT1PVdXxxQw8NOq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",
];

export const demoDriveFiles: DriveFile[] = [
  {
    id: "demo-file-1",
    name: "Projekt Aurora – Zeitplan Q1 2027",
    mimeType: "application/vnd.google-apps.document",
    modified: at(0, 8, 40),
    size: "186432",
    parents: ["root"],
  },
  {
    id: "demo-file-2",
    name: "Projekt Aurora – Angebot Kunde",
    mimeType: "application/vnd.google-apps.document",
    modified: at(-1, 15, 10),
    size: "94208",
    parents: ["root"],
  },
  {
    id: "demo-file-3",
    name: "Notizen Kundenabend",
    mimeType: "application/vnd.google-apps.document",
    modified: at(-1, 17, 25),
    size: "51200",
    parents: ["root"],
  },
  {
    id: "demo-file-4",
    name: "Budgetplanung 2027",
    mimeType: "application/vnd.google-apps.spreadsheet",
    modified: at(-3, 10, 30),
    size: "245760",
    parents: ["root"],
  },
  {
    id: "demo-file-5",
    name: "Präsentation Kundenabend",
    mimeType: "application/vnd.google-apps.presentation",
    modified: at(-2, 13, 45),
    size: "183296",
    parents: ["root"],
  },
  {
    id: "demo-file-6",
    name: "Rechnung 2026-1187.pdf",
    mimeType: "application/pdf",
    modified: at(-4, 9, 0),
    size: "128000",
    parents: ["root"],
  },
  {
    id: "demo-file-7",
    name: "Fotos Architektur",
    mimeType: "application/vnd.google-apps.folder",
    modified: at(-6, 12, 15),
    size: null,
    parents: ["root"],
  },
  {
    id: "demo-file-8",
    name: "Protokoll Workshop 03.12.",
    mimeType: "application/vnd.google-apps.document",
    modified: at(-13, 16, 50),
    size: "37888",
    parents: ["root"],
  },
  {
    id: "demo-file-9",
    name: "Reiseplanung Hamburg.pdf",
    mimeType: "application/pdf",
    modified: at(-5, 18, 20),
    size: "204800",
    parents: ["root"],
  },
  {
    id: "demo-file-10",
    name: "Grundriss Erdgeschoss.png",
    mimeType: "image/png",
    modified: at(-6, 12, 10),
    size: "13206",
    parents: ["demo-file-7"],
  },
  {
    id: "demo-file-11",
    name: "Fassade Eingang.png",
    mimeType: "image/png",
    modified: at(-6, 12, 12),
    size: "13206",
    parents: ["demo-file-7"],
  },
  {
    id: "demo-file-12",
    name: "Angebot Kunde.docx",
    mimeType: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    modified: at(-1, 14, 30),
    size: "61440",
    parents: ["root"],
  },
  {
    id: "demo-file-13",
    name: "Protokoll Workshop.txt",
    mimeType: "text/plain",
    modified: at(-2, 9, 15),
    size: "2048",
    parents: ["root"],
  },
  {
    id: "demo-file-14",
    name: "Archiv Unterlagen.zip",
    mimeType: "application/zip",
    modified: at(-8, 11, 45),
    size: "5242880",
    parents: ["root"],
  },
];

/* Strukturierte Beispielinhalte für die Docs-Ansicht. Jeder Eintrag gehört
 * zu einer Datei aus demoDriveFiles mit dem MIME-Typ eines Google-Dokuments. */
export const demoDocsContent: Record<
  string,
  { editable: boolean; text: string; blocks: DocsBlock[] }
> = {
  "demo-file-1": {
    editable: true,
    text:
      "Projektstatus Q1 2027\n\n" +
      "Der Zeitplan für das erste Quartal steht. Bitte bis Freitag prüfen und offene Fragen an Jonas Becker schicken.\n\n" +
      "Meilensteine\n" +
      "• Auftakt mit dem Kunden\n" +
      "• Abstimmung des Zeitplans\n" +
      "• Abnahme und Übergabe\n\n" +
      "Nächste Schritte\n" +
      "1. Folien für den Kundenabend ergänzen\n" +
      "2. Termin mit dem Einkauf bestätigen\n" +
      "3. Protokoll an das Team senden",
    blocks: [
      {
        kind: "heading",
        level: 1,
        text: "Projektstatus Q1 2027",
        runs: [{ text: "Projektstatus Q1 2027" }],
      },
      {
        kind: "paragraph",
        text: "Der Zeitplan für das erste Quartal steht. Bitte bis Freitag prüfen und offene Fragen an Jonas Becker schicken.",
        runs: [
          { text: "Der Zeitplan für das erste Quartal steht. " },
          { text: "Bitte bis Freitag prüfen", bold: true },
          { text: " und offene Fragen an " },
          { text: "Jonas Becker", italic: true },
          { text: " schicken." },
        ],
      },
      {
        kind: "heading",
        level: 2,
        text: "Meilensteine",
        runs: [{ text: "Meilensteine" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: false,
        text: "Auftakt mit dem Kunden",
        runs: [{ text: "Auftakt mit dem Kunden" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: false,
        text: "Abstimmung des Zeitplans",
        runs: [{ text: "Abstimmung des Zeitplans" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: false,
        text: "Abnahme und Übergabe",
        runs: [{ text: "Abnahme und Übergabe", bold: true }],
      },
      {
        kind: "heading",
        level: 2,
        text: "Nächste Schritte",
        runs: [{ text: "Nächste Schritte" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: true,
        text: "Folien für den Kundenabend ergänzen",
        runs: [{ text: "Folien für den Kundenabend ergänzen" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: true,
        text: "Termin mit dem Einkauf bestätigen",
        runs: [{ text: "Termin mit dem Einkauf bestätigen" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: true,
        text: "Protokoll an das Team senden",
        runs: [{ text: "Protokoll an das Team senden" }],
      },
    ],
  },
  "demo-file-2": {
    editable: true,
    text:
      "Leistungen im Überblick\n\n" +
      "• Konzeption und Abstimmung des Zeitplans\n" +
      "  • Workshops mit dem Fachbereich\n" +
      "  • Abstimmung der Meilensteine\n" +
      "• Umsetzung der Arbeitspakete 1 bis 3\n\n" +
      "Optionale Zusatzleistungen\n" +
      "1. Schulung des Teams\n" +
      "2. Wartung für drei Monate\n\n" +
      "Alle Preise sind Nettopreise und gelten bis Ende März.",
    blocks: [
      {
        kind: "heading",
        level: 1,
        text: "Leistungen im Überblick",
        runs: [{ text: "Leistungen im Überblick" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: false,
        text: "Konzeption und Abstimmung des Zeitplans",
        runs: [{ text: "Konzeption und Abstimmung des Zeitplans", bold: true }],
      },
      {
        kind: "listItem",
        level: 1,
        ordered: false,
        text: "Workshops mit dem Fachbereich",
        runs: [{ text: "Workshops mit dem Fachbereich" }],
      },
      {
        kind: "listItem",
        level: 1,
        ordered: false,
        text: "Abstimmung der Meilensteine",
        runs: [{ text: "Abstimmung der Meilensteine" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: false,
        text: "Umsetzung der Arbeitspakete 1 bis 3",
        runs: [{ text: "Umsetzung der Arbeitspakete 1 bis 3" }],
      },
      {
        kind: "heading",
        level: 2,
        text: "Optionale Zusatzleistungen",
        runs: [{ text: "Optionale Zusatzleistungen" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: true,
        text: "Schulung des Teams",
        runs: [{ text: "Schulung des Teams" }],
      },
      {
        kind: "listItem",
        level: 0,
        ordered: true,
        text: "Wartung für drei Monate",
        runs: [{ text: "Wartung für drei Monate" }],
      },
      {
        kind: "paragraph",
        text: "Alle Preise sind Nettopreise und gelten bis Ende März.",
        runs: [
          {
            text: "Alle Preise sind Nettopreise und gelten bis Ende März.",
            italic: true,
          },
        ],
      },
    ],
  },
  "demo-file-3": {
    editable: false,
    text:
      "Agenda Kundenabend\n\nAblauf für Donnerstag, 17:30 Uhr.\n\n" +
      "Zeit\tThema\tVerantwortlich\n" +
      "17:30\tBegrüßung\tMira Sandberg\n" +
      "18:00\tKurzvorstellung Projekt Aurora\tJonas Becker\n" +
      "18:30\tFragen und Austausch\tLena Hoffmann\n\n" +
      "Folien und Material liegen im Projektordner.",
    blocks: [
      {
        kind: "heading",
        level: 1,
        text: "Agenda Kundenabend",
        runs: [{ text: "Agenda Kundenabend" }],
      },
      {
        kind: "paragraph",
        text: "Ablauf für Donnerstag, 17:30 Uhr.",
        runs: [{ text: "Ablauf für Donnerstag, 17:30 Uhr." }],
      },
      {
        kind: "table",
        rows: [
          ["Zeit", "Thema", "Verantwortlich"],
          ["17:30", "Begrüßung", "Mira Sandberg"],
          ["18:00", "Kurzvorstellung Projekt Aurora", "Jonas Becker"],
          ["18:30", "Fragen und Austausch", "Lena Hoffmann"],
        ],
      },
      {
        kind: "paragraph",
        text: "Folien und Material liegen im Projektordner.",
        runs: [{ text: "Folien und Material liegen im Projektordner." }],
      },
    ],
  },
  "demo-file-8": {
    editable: true,
    text:
      "Rückblick und offene Punkte\n\n" +
      "Teilnehmende: Lena Hoffmann, Jonas Becker, Mira Sandberg\n\n" +
      "1. Rückblick auf die abgeschlossenen Arbeitspakete\n" +
      "2. Offene Punkte: Freigabe der Folien, Termin mit dem Einkauf\n" +
      "3. Nächste Schritte bis zum Kundenabend",
    blocks: [
      {
        kind: "heading",
        level: 1,
        text: "Rückblick und offene Punkte",
        runs: [{ text: "Rückblick und offene Punkte" }],
      },
      {
        kind: "paragraph",
        text: "Teilnehmende: Lena Hoffmann, Jonas Becker, Mira Sandberg",
        runs: [{ text: "Teilnehmende: Lena Hoffmann, Jonas Becker, Mira Sandberg" }],
      },
      {
        kind: "paragraph",
        text: "1. Rückblick auf die abgeschlossenen Arbeitspakete",
        runs: [{ text: "1. Rückblick auf die abgeschlossenen Arbeitspakete" }],
      },
      {
        kind: "paragraph",
        text: "2. Offene Punkte: Freigabe der Folien, Termin mit dem Einkauf",
        runs: [{ text: "2. Offene Punkte: Freigabe der Folien, Termin mit dem Einkauf" }],
      },
      {
        kind: "paragraph",
        text: "3. Nächste Schritte bis zum Kundenabend",
        runs: [{ text: "3. Nächste Schritte bis zum Kundenabend" }],
      },
    ],
  },
};
