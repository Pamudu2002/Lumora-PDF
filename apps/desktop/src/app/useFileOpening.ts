import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useState } from "react";
import { startMerge } from "@/features/merge/startMerge";
import { useDialogStore } from "@/stores/dialogs";
import { useDocumentsStore } from "@/stores/documents";
import { isMergeable, useMergeStore } from "@/stores/merge";
import { openFileDialog } from "./openFileDialog";

/** True for paths ending in .pdf (any case). */
export function isPdfPath(path: string): boolean {
  return /\.pdf$/i.test(path);
}

/** Ctrl+O opens the file dialog from anywhere. */
export function useOpenShortcut() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void openFileDialog();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, []);
}

/** Adds dropped files to the merge dialog if it is open. Otherwise opens one PDF, or starts a
 * merge with several files. */
function dropFiles(paths: string[], openDocument: (path: string) => Promise<void>) {
  const usable = paths.filter(isMergeable);
  const [first] = usable;
  if (first === undefined) return;
  const { open } = useDialogStore.getState();
  if (open === "merge") useMergeStore.getState().add(usable);
  // Another dialog is about something else.
  else if (open !== null) return;
  else if (usable.length === 1 && isPdfPath(first)) void openDocument(first);
  else startMerge(usable);
}

/**
 * Opens a PDF dropped anywhere on the window (Tauri delivers file paths through the webview's
 * drag-and-drop event). Returns true while files are dragged over the window.
 */
export function useFileDrop(): boolean {
  const openDocument = useDocumentsStore((s) => s.open);
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const { payload } = event;
        if (payload.type === "enter" || payload.type === "over") {
          setDragging(true);
        } else if (payload.type === "leave") {
          setDragging(false);
        } else {
          setDragging(false);
          dropFiles(payload.paths, openDocument);
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [openDocument]);

  return dragging;
}
