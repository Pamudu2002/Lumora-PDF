import * as RadixDialog from "@radix-ui/react-dialog";
import { useTranslation } from "react-i18next";
import { useDialogStore } from "@/stores/dialogs";
import { PaletteSearch } from "./PaletteSearch";

/** Every command in one searchable list (Ctrl+K). */
export function CommandPalette() {
  const { t } = useTranslation();
  const open = useDialogStore((s) => s.open === "palette");
  const hide = useDialogStore((s) => s.hide);
  return (
    <RadixDialog.Root
      open={open}
      onOpenChange={(next) => {
        if (!next) hide();
      }}
    >
      <RadixDialog.Portal>
        <RadixDialog.Overlay className="fixed inset-0 z-40 bg-scrim" />
        <RadixDialog.Content
          aria-describedby={undefined}
          className="fixed top-[14vh] left-1/2 z-50 flex max-h-[60vh] w-[min(560px,calc(100vw-32px))] -translate-x-1/2 flex-col overflow-hidden rounded-lg border border-line bg-surface-raised text-ink shadow-dialog"
        >
          <RadixDialog.Title className="sr-only">{t("palette.title")}</RadixDialog.Title>
          <PaletteSearch onClose={hide} />
        </RadixDialog.Content>
      </RadixDialog.Portal>
    </RadixDialog.Root>
  );
}
