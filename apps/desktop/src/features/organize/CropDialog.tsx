import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { CropForm } from "./CropForm";

export interface CropDialogProps {
  doc: OpenDocument;
}

/** Hides the edges of pages. */
export function CropDialog({ doc }: CropDialogProps) {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "crop");
  const hide = useDialogStore((s) => s.hide);
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
      title={t("crop.title")}
      description={t("crop.description")}
      size="lg"
      flush
    >
      <CropForm doc={doc} onClose={hide} />
    </Dialog>
  );
}
