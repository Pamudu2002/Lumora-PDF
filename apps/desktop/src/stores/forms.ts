import { create } from "zustand";
import { editErrorMessage } from "@/lib/errors";
import type { FieldTool } from "@/lib/formFields";
import {
  IpcError,
  editForm,
  getForm,
  type FieldChanges,
  type Form,
  type FormEdit,
  type FormField,
  type NewField,
  type Point,
  type Rect,
} from "@/lib/ipc";
import { useAnnotateStore } from "./annotate";
import { useDocumentsStore } from "./documents";
import { inOrder } from "./editQueue";

/** Something about one document. */
interface Target<T> {
  docId: number;
  at: T;
}

interface FormsState {
  /** The forms of open documents, once they have been read. */
  forms: Record<number, Form>;
  /** The revision each of them was read at. */
  revisions: Record<number, number>;
  /** Values that were just filled in, shown until the page is drawn with them; by
   * {@link fieldKey}. */
  pending: Record<string, string[]>;
  /** Text that didn't fit its field, by {@link fieldKey}. It stays there to be corrected. */
  rejected: Record<string, string>;
  /** The place the reader was last in. */
  active: Target<string> | null;
  /** The place that takes the focus as soon as it is on screen. */
  focusRequest: Target<string> | null;
  /** Documents whose notice about scripts was closed. */
  noticesSeen: Record<number, boolean>;

  /** Whether the Forms group changes fields instead of filling them in. */
  designing: boolean;
  /** The kind of field a click adds; null to select fields. */
  tool: FieldTool | null;
  /** The name that further radio buttons get, so they belong together. */
  group: string | null;
  /** The places picked in the designer. */
  selected: Target<string[]> | null;
  /** How far the picked places have been moved, before that is saved. */
  moving: Point | null;

  load: (docId: number, revision: number) => Promise<void>;
  /** Changes the form as one step. Resolves to the places that changed, or null (and shows why)
   * when it didn't work. */
  edit: (docId: number, edit: FormEdit) => Promise<string[] | null>;
  /** Fills in a field. `text` is what is shown meanwhile. */
  fill: (docId: number, field: FormField, value: string[]) => Promise<void>;
  /** Forgets text that didn't fit. */
  forget: (docId: number, fieldId: string) => void;
  setActive: (docId: number, widget: string) => void;
  requestFocus: (docId: number, widget: string) => void;
  focused: () => void;
  hideNotice: (docId: number) => void;

  setDesigning: (on: boolean) => void;
  setTool: (tool: FieldTool | null, group?: string) => void;
  select: (docId: number, widgets: string[]) => void;
  setMoving: (by: Point | null) => void;
  /** Adds fields and picks them. */
  add: (docId: number, fields: NewField[]) => Promise<string[] | null>;
  /** Changes how a field works or looks; shown at once. */
  update: (docId: number, id: string, changes: FieldChanges) => Promise<void>;
  /** Moves or resizes places; shown at once. */
  place: (docId: number, places: { id: string; rect: Rect }[]) => Promise<void>;
  remove: (docId: number, widgets: string[]) => Promise<void>;
  /** Moves the picked places a little; several moves in a row become one step. */
  nudge: (by: Point) => void;
  /** Saves what {@link FormsState.nudge} moved. */
  finishNudge: () => Promise<void>;
}

export function fieldKey(docId: number, fieldId: string): string {
  return `${docId}:${fieldId}`;
}

/** How long a new value is shown over the page after the document has it: the page is drawn
 * again. */
const PREVIEW_MS = 300;
/** How long after the last arrow key a move is saved. */
const NUDGE_MS = 400;

const NONE: readonly string[] = [];
let nudgeTimer: ReturnType<typeof setTimeout> | undefined;

/** A record without one entry. */
function without<K extends string | number, T>(record: Record<K, T>, key: K): Record<K, T> {
  const entries = Object.entries<T>(record).filter(([k]) => k !== String(key));
  return Object.fromEntries(entries) as Record<K, T>;
}

/** A field with the changes that show in its properties. A new name waits for the document, which
 * may have to put a path in front of it. */
function changed(field: FormField, changes: FieldChanges): FormField {
  return {
    ...field,
    required: changes.required ?? field.required,
    readOnly: changes.readOnly ?? field.readOnly,
    kind: changes.kind ?? field.kind,
    format: changes.format ?? field.format,
    style: changes.style ?? field.style,
  };
}

/** The places picked in a document. */
export function selectedPlaces(s: Pick<FormsState, "selected">, docId: number): readonly string[] {
  return s.selected?.docId === docId ? s.selected.at : NONE;
}

/** Whether fields are being changed instead of filled in. */
export function useDesigning(): boolean {
  const on = useFormsStore((s) => s.designing);
  return useAnnotateStore((s) => s.group === "forms") && on;
}

export const useFormsStore = create<FormsState>()((set, get) => {
  const show = (docId: number, revision: number, form: Form) => {
    if (revision < (get().revisions[docId] ?? 0)) return;
    const places = new Set(form.fields.flatMap((f) => f.widgets.map((w) => w.id)));
    set((s) => ({
      forms: { ...s.forms, [docId]: form },
      revisions: { ...s.revisions, [docId]: revision },
      selected:
        s.selected?.docId === docId
          ? { docId, at: s.selected.at.filter((id) => places.has(id)) }
          : s.selected,
    }));
  };

  /** Makes a change and reads the form as it is then. */
  const change = async (docId: number, edit: FormEdit): Promise<string[]> => {
    const outcome = await inOrder(docId, async () => {
      const done = await editForm(docId, edit);
      // Read before the page is drawn again, so both change together.
      const form = await getForm(docId).catch(() => null);
      if (form) show(docId, done.status.revision, form);
      return done;
    });
    useDocumentsStore.getState().applyStatus(docId, outcome.status);
    return outcome.annotations;
  };

  /** Makes a change that is shown before the document has it. */
  const preview = async (
    docId: number,
    apply: (field: FormField) => FormField,
    edit: FormEdit,
  ): Promise<void> => {
    const before = get().forms[docId];
    if (!before) return;
    const after = { ...before, fields: before.fields.map(apply) };
    set((s) => ({ forms: { ...s.forms, [docId]: after } }));
    const done = await get().edit(docId, edit);
    if (done) return;
    // Unless something newer is shown by now.
    set((s) => (s.forms[docId] === after ? { forms: { ...s.forms, [docId]: before } } : s));
  };

  return {
    forms: {},
    revisions: {},
    pending: {},
    rejected: {},
    active: null,
    focusRequest: null,
    noticesSeen: {},
    designing: false,
    tool: null,
    group: null,
    selected: null,
    moving: null,

    load: async (docId, revision) => {
      if (get().revisions[docId] === revision && get().forms[docId]) return;
      const form = await getForm(docId);
      if (useDocumentsStore.getState().docs.some((d) => d.id === docId)) {
        show(docId, revision, form);
      }
    },

    edit: async (docId, edit) => {
      try {
        return await change(docId, edit);
      } catch (error) {
        useDocumentsStore.getState().reportFailure(docId, editErrorMessage(error));
        return null;
      }
    },

    fill: async (docId, { id }, value) => {
      const key = fieldKey(docId, id);
      set((s) => ({
        pending: { ...s.pending, [key]: value },
        rejected: without(s.rejected, key),
      }));
      const settle = () => {
        // Something newer may have been typed meanwhile.
        if (get().pending[key] === value) set((s) => ({ pending: without(s.pending, key) }));
      };
      try {
        await change(docId, { type: "fill", values: [{ id, value }] });
        setTimeout(settle, PREVIEW_MS);
      } catch (error) {
        settle();
        if (error instanceof IpcError && error.kind === "invalidValue") {
          set((s) => ({ rejected: { ...s.rejected, [key]: value[0] ?? "" } }));
        } else {
          useDocumentsStore.getState().reportFailure(docId, editErrorMessage(error));
        }
      }
    },

    forget: (docId, fieldId) => {
      set((s) => ({ rejected: without(s.rejected, fieldKey(docId, fieldId)) }));
    },

    setActive: (docId, widget) => {
      set({ active: { docId, at: widget } });
    },

    requestFocus: (docId, widget) => {
      set({ focusRequest: { docId, at: widget }, active: { docId, at: widget } });
    },

    focused: () => {
      set({ focusRequest: null });
    },

    hideNotice: (docId) => {
      set((s) => ({ noticesSeen: { ...s.noticesSeen, [docId]: true } }));
    },

    setDesigning: (on) => {
      void get().finishNudge();
      set({ designing: on, tool: null, group: null, selected: null });
    },

    setTool: (tool, group) => {
      void get().finishNudge();
      set({ designing: true, tool, group: group ?? null, selected: null });
    },

    select: (docId, widgets) => {
      void get().finishNudge();
      set({ selected: { docId, at: widgets } });
    },

    setMoving: (by) => {
      set({ moving: by });
    },

    add: async (docId, fields) => {
      const added = await get().edit(docId, { type: "add", fields });
      if (added && get().designing) set({ selected: { docId, at: added } });
      return added;
    },

    update: async (docId, id, changes) => {
      await preview(docId, (field) => (field.id === id ? changed(field, changes) : field), {
        type: "update",
        id,
        changes,
      });
    },

    place: async (docId, places) => {
      const rects = new Map(places.map((p) => [p.id, p.rect]));
      set({ moving: null });
      await preview(
        docId,
        (field) => ({
          ...field,
          widgets: field.widgets.map((w) => ({ ...w, rect: rects.get(w.id) ?? w.rect })),
        }),
        { type: "place", places },
      );
    },

    remove: async (docId, widgets) => {
      if (widgets.length === 0) return;
      set({ selected: null, moving: null });
      await get().edit(docId, { type: "delete", widgets });
    },

    nudge: (by) => {
      set(({ moving }) => ({ moving: { x: (moving?.x ?? 0) + by.x, y: (moving?.y ?? 0) + by.y } }));
      clearTimeout(nudgeTimer);
      nudgeTimer = setTimeout(() => void get().finishNudge(), NUDGE_MS);
    },

    finishNudge: async () => {
      if (nudgeTimer === undefined) return;
      clearTimeout(nudgeTimer);
      nudgeTimer = undefined;
      const { selected, moving, forms } = get();
      if (!selected || !moving) return;
      const places = (forms[selected.docId]?.fields ?? [])
        .flatMap((f) => f.widgets)
        .filter((w) => selected.at.includes(w.id))
        .map(({ id, rect }) => ({
          id,
          rect: { ...rect, x: rect.x + moving.x, y: rect.y + moving.y },
        }));
      await get().place(selected.docId, places);
    },
  };
});

// Forget the forms of documents that were closed.
useDocumentsStore.subscribe(({ docs }, previous) => {
  const closed = previous.docs.filter((d) => !docs.some((open) => open.id === d.id));
  if (closed.length === 0) return;
  useFormsStore.setState((s) => {
    let { forms, revisions, noticesSeen } = s;
    for (const { id } of closed) {
      forms = without(forms, id);
      revisions = without(revisions, id);
      noticesSeen = without(noticesSeen, id);
    }
    const isClosed = (target: Target<unknown> | null) => closed.some((d) => d.id === target?.docId);
    return {
      forms,
      revisions,
      noticesSeen,
      active: isClosed(s.active) ? null : s.active,
      selected: isClosed(s.selected) ? null : s.selected,
    };
  });
});
