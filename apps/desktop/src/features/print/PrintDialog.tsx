import { useTranslation } from "react-i18next";
import { Dialog } from "@/components/ui/Dialog";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { PRINT_DPI } from "./printImages";
import { PrintForm } from "./PrintForm";

export interface PrintDialogProps {
  doc: OpenDocument;
}

/**
 * Lumora's print window (Ctrl+P): printer, copies, layout, pages, color and both sides, with a
 * preview. Pages are rendered at 300 dpi and sent straight to the printer; the system print
 * dialog is still one click away for anything else.
 */
export function PrintDialog({ doc }: PrintDialogProps) {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "print");
  const hide = useDialogStore((s) => s.hide);

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
      title={t("print.title")}
      description={t("print.quality", { dpi: PRINT_DPI })}
      size="xl"
      flush
    >
      {/* Mounted only while open, so each print starts from fresh settings. */}
      <PrintForm doc={doc} onClose={hide} />
    </Dialog>
  );
}
