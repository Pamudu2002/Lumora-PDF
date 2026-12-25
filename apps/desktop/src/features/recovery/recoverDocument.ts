import { recoverChanges, type RecoverableDocument } from "@/lib/ipc";
import { samePath, useDocumentsStore } from "@/stores/documents";
import { inOrder } from "@/stores/editQueue";

function openDocId(path: string): number | null {
  return useDocumentsStore.getState().docs.find((d) => samePath(d.path, path))?.id ?? null;
}

/** Opens a file and waits for its password if it needs one. Null when it didn't open. */
async function openFile(path: string): Promise<number | null> {
  await useDocumentsStore.getState().open(path);
  if (!useDocumentsStore.getState().passwordPrompt) return openDocId(path);
  return new Promise((resolve) => {
    const stop = useDocumentsStore.subscribe(({ passwordPrompt, opening }) => {
      if (passwordPrompt || opening) return;
      stop();
      resolve(openDocId(path));
    });
  });
}

/** Opens a document and puts its unsaved changes back. Throws when they can't be. */
export async function recoverDocument({ id, path }: RecoverableDocument): Promise<void> {
  const docId = await openFile(path);
  if (docId === null) throw new Error("the document didn't open");
  const status = await inOrder(docId, () => recoverChanges(id, docId));
  useDocumentsStore.getState().applyStatus(docId, status);
}
