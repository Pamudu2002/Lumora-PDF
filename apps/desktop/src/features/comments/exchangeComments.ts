// Writing comments to a file and reading them from one.
import { open, save } from "@tauri-apps/plugin-dialog";
import { settleEdits } from "@/features/annotate/saveChanges";
import { i18n } from "@/i18n";
import { editErrorMessage } from "@/lib/errors";
import { exportComments, importComments, type CommentFormat, type OpenDocument } from "@/lib/ipc";
import { useDocumentsStore } from "@/stores/documents";
import { inOrder } from "@/stores/editQueue";

const EXTENSIONS: Record<CommentFormat, string> = { markdown: "md", csv: "csv", xfdf: "xfdf" };

/** Asks where to, then writes the comments there. True when a file was written. */
export async function saveComments(doc: OpenDocument, format: CommentFormat): Promise<boolean> {
  await settleEdits(doc.id);
  const extension = EXTENSIONS[format];
  const path = await save({
    defaultPath: doc.path.replace(/(\.pdf)?$/i, `-comments.${extension}`),
    filters: [{ name: i18n.t(`comments.formats.${format}`), extensions: [extension] }],
  });
  if (path === null) return false;
  try {
    await exportComments(doc.id, path, format);
    return true;
  } catch {
    useDocumentsStore.getState().reportFailure(doc.id, i18n.t("comments.exportFailed"));
    return false;
  }
}

/** Asks for an XFDF file and adds its comments. Resolves to how many were new, or null. */
export async function loadComments(doc: OpenDocument): Promise<number | null> {
  await settleEdits(doc.id);
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: i18n.t("comments.formats.xfdf"), extensions: ["xfdf"] }],
  });
  if (typeof path !== "string") return null;
  const { applyStatus, reportFailure } = useDocumentsStore.getState();
  try {
    const { annotations, status } = await inOrder(doc.id, () => importComments(doc.id, path));
    applyStatus(doc.id, status);
    return annotations.length;
  } catch (error) {
    const known = editErrorMessage(error);
    const message =
      known === i18n.t("editErrors.fallback") ? i18n.t("comments.importFailed") : known;
    reportFailure(doc.id, message);
    return null;
  }
}
