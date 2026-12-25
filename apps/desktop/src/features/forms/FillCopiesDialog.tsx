import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { FillCopiesForm } from "./FillCopiesForm";

export interface FillCopiesDialogProps {
  doc: OpenDocument;
}

/** Makes a filled copy of the form for each line of a table. */
export function FillCopiesDialog({ doc }: FillCopiesDialogProps) {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "fillCopies");
  const hide = useDialogStore((s) => s.hide);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
      title={t("fillCopies.title")}
      description={t("fillCopies.description")}
      flush
    >
      <FillCopiesForm doc={doc} onClose={hide} />
    </Dialog>
  );
}
