import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { useMergeStore } from "@/stores/merge";

/** Opens the merge dialog with these files, after an open document if there is one. */
export function startMerge(paths: readonly string[], first?: OpenDocument): void {
  useMergeStore.getState().reset(paths, first);
  useDialogStore.getState().show("merge");
}
