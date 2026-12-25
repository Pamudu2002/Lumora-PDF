import { useEffect, type RefObject } from "react";
import { useFormsStore } from "@/stores/forms";

/** Focuses a control when its field is asked for, also when its page only now came on screen. */
export function useFieldFocus(
  control: RefObject<HTMLElement | null>,
  docId: number,
  widgetId: string,
): void {
  const wanted = useFormsStore(
    (s) => s.focusRequest?.docId === docId && s.focusRequest.at === widgetId,
  );
  useEffect(() => {
    const element = control.current;
    if (!wanted || !element) return;
    element.focus({ preventScroll: true });
    if (element instanceof HTMLInputElement) element.select();
    useFormsStore.getState().focused();
  }, [wanted, control]);
}
