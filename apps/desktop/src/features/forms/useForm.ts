import { useEffect } from "react";
import type { Form, OpenDocument } from "@/lib/ipc";
import { useFormsStore } from "@/stores/forms";

/** Reads the document's form, and again after every change to the document. */
export function useForm(doc: OpenDocument): Form | undefined {
  const { id, revision } = doc;
  const load = useFormsStore((s) => s.load);
  useEffect(() => {
    // A form that can't be read is still shown as part of the pages.
    load(id, revision).catch(() => undefined);
  }, [id, revision, load]);
  return useFormsStore((s) => s.forms[id]);
}
