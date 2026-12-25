import { useEffect } from "react";
import { useDialogStore } from "@/stores/dialogs";

/** Ctrl+K opens and closes the command palette, unless another dialog is open. */
export function usePaletteShortcut() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "k") {
        return;
      }
      e.preventDefault();
      const { open, show, hide } = useDialogStore.getState();
      if (open === "palette") hide();
      else if (document.querySelector('[role="dialog"], [role="alertdialog"]') === null) {
        show("palette");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, []);
}
