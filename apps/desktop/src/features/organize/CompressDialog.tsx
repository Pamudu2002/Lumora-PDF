import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { CompressForm } from "./CompressForm";

export interface CompressDialogProps {
  doc: OpenDocument;
}

/** Makes a smaller copy of the document and shows what that gained before it is saved. */
export function CompressDialog({ doc }: CompressDialogProps) {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "compress");
  const hide = useDialogStore((s) => s.hide);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
      title={t("compress.title")}
      description={t("compress.description")}
      flush
    >
      <CompressForm doc={doc} onClose={hide} />
    </Dialog>
  );
}
