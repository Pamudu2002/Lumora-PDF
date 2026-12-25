import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { SplitForm } from "./SplitForm";

export interface SplitDialogProps {
  doc: OpenDocument;
}

/** Splits the document into several new files. */
export function SplitDialog({ doc }: SplitDialogProps) {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "split");
  const hide = useDialogStore((s) => s.hide);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
      title={t("split.title")}
      description={t("split.description")}
      flush
    >
      <SplitForm doc={doc} onClose={hide} />
    </Dialog>
  );
}
