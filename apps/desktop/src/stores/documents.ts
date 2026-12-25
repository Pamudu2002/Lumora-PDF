import { create } from "zustand";
import { i18n } from "@/i18n";
import { editErrorMessage, openErrorMessage } from "@/lib/errors";
import {
  IpcError,
  closeDocument,
  openDocument,
  redoEdit,
  saveDocument,
  saveDocumentAs,
  saveView,
  undoEdit,
  type EditStatus,
  type OpenDocument,
  type SavedView,
} from "@/lib/ipc";
import { fileNameOf } from "@/lib/paths";
import { inOrder, unfinishedEdits } from "./editQueue";
import { useSearchStore } from "./search";
import { useSettingsStore } from "./settings";
import { clampZoom, useViewerStore, type DocView, type ZoomMode } from "./viewer";

const ZOOM_MODES: readonly string[] = [
  "custom",
  "fitWidth",
  "fitPage",
  "auto",
] satisfies ZoomMode[];

/** The view a document opens with before anything was saved for it: the default settings. */
function defaultView(): Partial<DocView> {
  const { defaultZoom, defaultLayout } = useSettingsStore.getState();
  const view: Partial<DocView> = { layout: defaultLayout };
  if (defaultZoom === "auto" || defaultZoom === "fitWidth" || defaultZoom === "fitPage") {
    view.zoomMode = defaultZoom;
  } else {
    view.zoomMode = "custom";
    view.zoom = clampZoom(Number(defaultZoom) / 100);
  }
  return view;
}

/** The parts of a saved view that the viewer can use. */
function restoredView(view: SavedView, pageCount: number): Partial<DocView> {
  const restored: Partial<DocView> = defaultView();
  if (view.page > 0 && view.page < pageCount) restored.currentPage = view.page;
  if (view.zoomMode && ZOOM_MODES.includes(view.zoomMode)) {
    restored.zoomMode = view.zoomMode as ZoomMode;
  }
  if (view.zoom !== null && restored.zoomMode === "custom") restored.zoom = clampZoom(view.zoom);
  return restored;
}

/** Saves how a document is being viewed, so it reopens there. */
export function rememberView(doc: OpenDocument): void {
  const view = useViewerStore.getState().views[doc.id];
  if (!view) return;
  void saveView(doc.path, {
    page: view.currentPage,
    zoom: view.zoom,
    zoomMode: view.zoomMode,
  }).catch(() => undefined);
}

/** A file that failed to open, with a user-facing message. */
export interface OpenFailure {
  fileName: string;
  message: string;
}

interface DocumentsState {
  /** Open documents, in tab order. */
  docs: OpenDocument[];
  /** The document shown, or null on the home screen. */
  activeId: number | null;
  /** Documents with unsaved changes. */
  dirty: Record<number, boolean>;
  /** What can be undone and redone, for documents that have been changed. */
  history: Record<number, { canUndo: boolean; canRedo: boolean }>;
  /** Documents being saved. */
  saving: Record<number, boolean>;
  /** A close waiting for the user to confirm that unsaved changes may be lost. */
  pendingClose: number | null;
  /** True while a file is opening. */
  opening: boolean;
  /** The last failure, shown until dismissed or the next open. */
  failure: OpenFailure | null;
  /** A protected file waiting for its password; `wrong` after a password that didn't work. */
  passwordPrompt: { path: string; fileName: string; wrong: boolean } | null;
  /** Opens a file in a new tab, or switches to its tab if it's already open. */
  open: (path: string, password?: string) => Promise<void>;
  /** Tries the password for the file in {@link passwordPrompt}. */
  submitPassword: (password: string) => Promise<void>;
  cancelPassword: () => void;
  activate: (docId: number) => void;
  /** Activates the next (`dir` 1) or previous tab, wrapping around. */
  activateNext: (dir: 1 | -1) => void;
  /** Closes a document (the active one by default); asks first if it has unsaved changes. */
  close: (docId?: number) => Promise<void>;
  confirmClose: () => Promise<void>;
  /** Saves the document waiting to close, then closes it (unless saving failed). */
  saveAndClose: () => Promise<void>;
  cancelClose: () => void;
  /** Moves a tab to position `index`. */
  move: (docId: number, index: number) => void;
  setDirty: (docId: number, dirty: boolean) => void;
  /** Takes over a document's state after a change, undo, redo or save. */
  applyStatus: (docId: number, status: EditStatus) => void;
  undo: (docId: number) => Promise<void>;
  redo: (docId: number) => Promise<void>;
  /** Saves a document. Resolves to false (and shows why) when it didn't work. */
  save: (docId: number) => Promise<boolean>;
  /** Saves a document as a new file, which its tab then shows. */
  saveAs: (docId: number, path: string) => Promise<boolean>;
  /** Shows a message about a document. */
  reportFailure: (docId: number, message: string) => void;
  dismissFailure: () => void;
}

/** Paths compare equal regardless of slash direction and (as on Windows) letter case. */
export function samePath(a: string, b: string): boolean {
  const norm = (p: string) => p.replace(/\//g, "\\").toLowerCase();
  return norm(a) === norm(b);
}

/** The active document. */
export function selectActiveDoc(s: DocumentsState): OpenDocument | null {
  return s.docs.find((d) => d.id === s.activeId) ?? null;
}

/** A per-document record without one document. */
function without<T>(record: Record<number, T>, docId: number): Record<number, T> {
  return Object.fromEntries(Object.entries(record).filter(([id]) => Number(id) !== docId));
}

export const useDocumentsStore = create<DocumentsState>()((set, get) => {
  const closeNow = async (docId: number) => {
    const { docs, activeId } = get();
    const index = docs.findIndex((d) => d.id === docId);
    if (index < 0) return;
    const doc = docs[index];
    if (doc) rememberView(doc);
    const rest = docs.filter((d) => d.id !== docId);
    // Closing the active tab shows its right neighbour, or the left one at the end.
    const nextActive =
      activeId === docId ? (rest[Math.min(index, rest.length - 1)]?.id ?? null) : activeId;
    set((s) => ({
      docs: rest,
      activeId: nextActive,
      dirty: without(s.dirty, docId),
      history: without(s.history, docId),
    }));
    useSearchStore.getState().clear(docId);
    useViewerStore.getState().remove(docId);
    await closeDocument(docId).catch(() => undefined);
  };

  return {
    docs: [],
    activeId: null,
    dirty: {},
    history: {},
    saving: {},
    pendingClose: null,
    opening: false,
    failure: null,
    passwordPrompt: null,

    open: async (path, password) => {
      const existing = get().docs.find((d) => samePath(d.path, path));
      if (existing) {
        set({ activeId: existing.id, failure: null });
        return;
      }
      set({ opening: true, failure: null });
      try {
        const { doc, view } = await openDocument(path, password);
        const restored = restoredView(view, doc.info.pageCount);
        useViewerStore.getState().init(doc.id, restored);
        if (restored.currentPage !== undefined) {
          useViewerStore.getState().goToPage(doc.id, restored.currentPage);
        }
        set((s) => ({
          docs: [...s.docs, doc],
          activeId: doc.id,
          opening: false,
          passwordPrompt: null,
        }));
      } catch (error) {
        if (
          error instanceof IpcError &&
          (error.kind === "passwordRequired" || error.kind === "wrongPassword")
        ) {
          set({
            opening: false,
            passwordPrompt: {
              path,
              fileName: fileNameOf(path),
              wrong: error.kind === "wrongPassword",
            },
          });
          return;
        }
        set({
          passwordPrompt: null,
          opening: false,
          failure: { fileName: fileNameOf(path), message: openErrorMessage(error) },
        });
      }
    },

    submitPassword: async (password) => {
      const prompt = get().passwordPrompt;
      if (prompt) await get().open(prompt.path, password);
    },

    cancelPassword: () => {
      set({ passwordPrompt: null });
    },

    activate: (docId) => {
      if (get().docs.some((d) => d.id === docId)) set({ activeId: docId });
    },

    activateNext: (dir) => {
      const { docs, activeId } = get();
      if (docs.length < 2) return;
      const index = docs.findIndex((d) => d.id === activeId);
      const next = docs[(index + dir + docs.length) % docs.length];
      if (next) set({ activeId: next.id });
    },

    close: async (docId) => {
      const id = docId ?? get().activeId;
      if (id === null) return;
      // A comment that was just typed may still be on its way into the document.
      const unfinished = unfinishedEdits(id);
      if (unfinished) await unfinished;
      if (get().dirty[id]) {
        set({ pendingClose: id, activeId: id });
        return;
      }
      await closeNow(id);
    },

    confirmClose: async () => {
      const id = get().pendingClose;
      set({ pendingClose: null });
      if (id !== null) await closeNow(id);
    },

    saveAndClose: async () => {
      const id = get().pendingClose;
      set({ pendingClose: null });
      if (id !== null && (await get().save(id))) await closeNow(id);
    },

    cancelClose: () => {
      set({ pendingClose: null });
    },

    move: (docId, index) => {
      const { docs } = get();
      const from = docs.findIndex((d) => d.id === docId);
      const doc = docs[from];
      if (!doc) return;
      const to = Math.max(0, Math.min(docs.length - 1, index));
      if (to === from) return;
      const next = docs.filter((d) => d.id !== docId);
      next.splice(to, 0, doc);
      set({ docs: next });
    },

    setDirty: (docId, dirty) => {
      set((s) => ({ dirty: { ...s.dirty, [docId]: dirty } }));
    },

    applyStatus: (docId, { revision, dirty, canUndo, canRedo, pageSizes }) => {
      const doc = get().docs.find((d) => d.id === docId);
      // Replies can arrive out of order when changes follow each other quickly.
      if (!doc || revision < doc.revision) return;
      const pages = pageSizes
        ? {
            pageSizes,
            pagesRevision: revision,
            info: { ...doc.info, pageCount: pageSizes.length },
          }
        : null;
      set((s) => ({
        docs: s.docs.map((d) =>
          d.id === docId && (d.revision !== revision || pages) ? { ...d, revision, ...pages } : d,
        ),
        dirty: { ...s.dirty, [docId]: dirty },
        history: { ...s.history, [docId]: { canUndo, canRedo } },
      }));
      if (!pageSizes) return;
      // Results and the current page would point to other pages now.
      useSearchStore.getState().clear(docId);
      const { views, setCurrentPage } = useViewerStore.getState();
      const last = Math.max(0, pageSizes.length - 1);
      if ((views[docId]?.currentPage ?? 0) > last) setCurrentPage(docId, last);
    },

    undo: async (docId) => {
      try {
        get().applyStatus(docId, await inOrder(docId, () => undoEdit(docId)));
      } catch (error) {
        get().reportFailure(docId, editErrorMessage(error));
      }
    },

    redo: async (docId) => {
      try {
        get().applyStatus(docId, await inOrder(docId, () => redoEdit(docId)));
      } catch (error) {
        get().reportFailure(docId, editErrorMessage(error));
      }
    },

    save: async (docId) => {
      if (get().saving[docId]) return false;
      set((s) => ({ saving: { ...s.saving, [docId]: true } }));
      try {
        get().applyStatus(docId, await inOrder(docId, () => saveDocument(docId)));
        return true;
      } catch (error) {
        get().reportFailure(docId, editErrorMessage(error));
        return false;
      } finally {
        set((s) => ({ saving: without(s.saving, docId) }));
      }
    },

    saveAs: async (docId, path) => {
      if (get().saving[docId]) return false;
      if (get().docs.some((d) => d.id !== docId && samePath(d.path, path))) {
        get().reportFailure(docId, i18n.t("editErrors.openInTab"));
        return false;
      }
      set((s) => ({ saving: { ...s.saving, [docId]: true } }));
      try {
        const saved = await inOrder(docId, () => saveDocumentAs(docId, path));
        const { fileName } = saved;
        set((s) => ({
          docs: s.docs.map((d) => (d.id === docId ? { ...d, path: saved.path, fileName } : d)),
        }));
        get().applyStatus(docId, saved.status);
        return true;
      } catch (error) {
        get().reportFailure(docId, editErrorMessage(error));
        return false;
      } finally {
        set((s) => ({ saving: without(s.saving, docId) }));
      }
    },

    reportFailure: (docId, message) => {
      const fileName = get().docs.find((d) => d.id === docId)?.fileName ?? "";
      set({ failure: { fileName, message } });
    },

    dismissFailure: () => {
      set({ failure: null });
    },
  };
});
