import { useEffect } from "react";
import { useAnnotateStore } from "@/stores/annotate";
import { useFormsStore } from "@/stores/forms";
import { stepField } from "./focusField";

/** Tab goes from the pages to the form: to the field after the last one, or to the first. */
export function useFieldKeys(docId: number): void {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.key !== "Tab") return;
      if (e.shiftKey || e.ctrlKey || e.altKey || e.metaKey) return;
      const { group } = useAnnotateStore.getState();
      const filling =
        group === "view" || (group === "forms" && !useFormsStore.getState().designing);
      const { target } = e;
      const onPages =
        target === document.body ||
        (target instanceof Element && target.matches("[data-document-view]"));
      if (filling && onPages && stepField(docId, 1)) e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId]);
}
