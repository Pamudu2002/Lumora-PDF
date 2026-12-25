// What can be done with a whole form.
import { open, save } from "@tauri-apps/plugin-dialog";
import { settleEdits } from "@/features/annotate/saveChanges";
import { i18n } from "@/i18n";
import { editErrorMessage } from "@/lib/errors";
import {
  detectFormFields,
  exportFormData,
  importFormData,
  type FormDataFormat,
  type OpenDocument,
} from "@/lib/ipc";
import { fileNameOf } from "@/lib/paths";
import { useDocumentsStore } from "@/stores/documents";
import { inOrder } from "@/stores/editQueue";
import { useFormsStore } from "@/stores/forms";
import { useJobsStore } from "@/stores/jobs";

export const DATA_FORMATS: readonly FormDataFormat[] = ["fdf", "xfdf", "json", "csv"];

/** The field the reader was last in. */
export function activeField(docId: number): string | null {
  const { active, forms } = useFormsStore.getState();
  if (active?.docId !== docId) return null;
  const field = forms[docId]?.fields.find((f) => f.widgets.some((w) => w.id === active.at));
  return field?.id ?? null;
}

/** Resets, clears or flattens some fields, or the whole form. */
export async function changeForm(
  docId: number,
  type: "reset" | "clear" | "flatten",
  fields: string[] | null = null,
): Promise<void> {
  await settleEdits(docId);
  // Text that didn't fit would hide the values that are there now.
  useFormsStore.setState({ rejected: {} });
  await useFormsStore.getState().edit(docId, { type, fields });
}

/** Asks where to, then writes the values of the form there. */
export async function exportData(doc: OpenDocument, format: FormDataFormat): Promise<void> {
  await settleEdits(doc.id);
  const path = await save({
    defaultPath: doc.path.replace(/(\.pdf)?$/i, `-data.${format}`),
    filters: [{ name: i18n.t(`forms.formats.${format}`), extensions: [format] }],
  });
  if (path === null) return;
  try {
    await exportFormData(doc.id, path, format);
    const message = i18n.t("forms.exported", { file: fileNameOf(path) });
    useJobsStore.getState().finish({ ok: true, message });
  } catch {
    useDocumentsStore.getState().reportFailure(doc.id, i18n.t("forms.exportFailed"));
  }
}

/** Asks for a file with values and fills in the form with them. */
export async function importData(doc: OpenDocument): Promise<void> {
  await settleEdits(doc.id);
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: i18n.t("forms.dataFiles"), extensions: [...DATA_FORMATS] }],
  });
  if (typeof path !== "string") return;
  const { applyStatus, reportFailure } = useDocumentsStore.getState();
  try {
    const { annotations, status } = await inOrder(doc.id, () => importFormData(doc.id, path));
    useFormsStore.setState({ rejected: {} });
    applyStatus(doc.id, status);
    const file = fileNameOf(path);
    const message =
      annotations.length > 0
        ? i18n.t("forms.imported", { file })
        : i18n.t("forms.importedNothing", { file });
    useJobsStore.getState().finish({ ok: annotations.length > 0, message });
  } catch (error) {
    const known = editErrorMessage(error);
    reportFailure(
      doc.id,
      known === i18n.t("editErrors.fallback") ? i18n.t("forms.importFailed") : known,
    );
  }
}

/** Looks for places that look like fields and adds a field at each, as one step. */
export async function findFields(doc: OpenDocument): Promise<void> {
  await settleEdits(doc.id);
  const { run, finish } = useJobsStore.getState();
  const found = await run(i18n.t("forms.finding"), (job) => detectFormFields(job, doc.id));
  if (!found) return;
  const count = found.result.length;
  if (count === 0) {
    finish({ ok: true, message: i18n.t("forms.foundNothing") });
    return;
  }
  const { setDesigning, add } = useFormsStore.getState();
  setDesigning(true);
  const added = await add(doc.id, found.result);
  if (!added) return;
  // Nothing stays picked, so an arrow key doesn't move them all.
  useFormsStore.getState().select(doc.id, []);
  finish({ ok: true, message: i18n.t("forms.found", { count }) });
}
