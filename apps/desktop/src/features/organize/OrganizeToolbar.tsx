import {
  ChevronDown,
  Crop,
  FileOutput,
  FoldVertical,
  Merge,
  Plus,
  RotateCcw,
  RotateCw,
  SquareSplitHorizontal,
  Trash2,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem } from "@/components/ui/Menu";
import { startMerge } from "@/features/merge/startMerge";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { useOrganizeStore, useSelectedPages } from "@/stores/organize";
import {
  choosePdfToInsert,
  choosePicturesToInsert,
  deletePages,
  extractSelected,
  rotatePages,
} from "./pageActions";
import { ThumbnailSize } from "./ThumbnailSize";

const ICON = { size: 18, strokeWidth: 1.75 } as const;
const SMALL_ICON = { size: 16, strokeWidth: 1.75, "aria-hidden": true } as const;

export interface OrganizeToolbarProps {
  doc: OpenDocument;
}

/** The secondary toolbar of the Organize group. */
export function OrganizeToolbar({ doc }: OrganizeToolbarProps) {
  const { t } = useTranslation();
  const show = useDialogStore((s) => s.show);
  const setInsertion = useOrganizeStore((s) => s.setInsertion);
  const nothingSelected = useSelectedPages(doc.id).length === 0;

  return (
    <div
      role="toolbar"
      aria-label={t("organize.label")}
      className="flex h-subtoolbar flex-none items-center gap-0.5 border-b border-line bg-surface px-2"
    >
      <Menu
        trigger={
          <Button size="sm" variant="ghost">
            <Plus {...SMALL_ICON} />
            {t("organize.insert")}
            <ChevronDown {...SMALL_ICON} />
          </Button>
        }
      >
        <MenuItem
          onSelect={() => {
            setInsertion({ kind: "blank" });
          }}
        >
          {t("organize.insertBlank")}
        </MenuItem>
        <MenuItem onSelect={() => void choosePdfToInsert()}>{t("organize.insertPdf")}</MenuItem>
        <MenuItem onSelect={() => void choosePicturesToInsert()}>
          {t("organize.insertPictures")}
        </MenuItem>
      </Menu>
      <Button
        size="sm"
        variant="ghost"
        onClick={() => {
          startMerge([], doc);
        }}
      >
        <Merge {...SMALL_ICON} />
        {t("organize.merge")}
      </Button>
      <Button
        size="sm"
        variant="ghost"
        onClick={() => {
          show("split");
        }}
      >
        <SquareSplitHorizontal {...SMALL_ICON} />
        {t("organize.split")}
      </Button>
      <Button
        size="sm"
        variant="ghost"
        disabled={nothingSelected}
        onClick={() => void extractSelected(doc)}
      >
        <FileOutput {...SMALL_ICON} />
        {t("organize.extract")}
      </Button>
      <Divider />
      <IconButton
        label={t("organize.rotateLeft")}
        icon={<RotateCcw {...ICON} />}
        disabled={nothingSelected}
        onClick={() => void rotatePages(doc.id, -90)}
      />
      <IconButton
        label={t("organize.rotateRight")}
        icon={<RotateCw {...ICON} />}
        disabled={nothingSelected}
        onClick={() => void rotatePages(doc.id, 90)}
      />
      <IconButton
        label={t("organize.crop")}
        icon={<Crop {...ICON} />}
        onClick={() => {
          show("crop");
        }}
      />
      <IconButton
        label={t("organize.deletePages")}
        shortcut="Del"
        icon={<Trash2 {...ICON} />}
        disabled={nothingSelected}
        onClick={() => void deletePages(doc)}
      />
      <Divider />
      <Button
        size="sm"
        variant="ghost"
        onClick={() => {
          show("compress");
        }}
      >
        <FoldVertical {...SMALL_ICON} />
        {t("organize.compress")}
      </Button>
      <span className="flex-1" />
      <ThumbnailSize />
    </div>
  );
}

function Divider() {
  return <span aria-hidden className="mx-1.5 h-5 w-px flex-none bg-line" />;
}
