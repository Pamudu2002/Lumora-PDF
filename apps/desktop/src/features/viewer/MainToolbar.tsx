import { ChevronDown, PanelLeft, Printer, Redo2, Search, Settings, Undo2, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem } from "@/components/ui/Menu";
import { saveChanges, saveChangesAs } from "@/features/annotate/saveChanges";
import { cn } from "@/lib/cn";
import type { OpenDocument } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { useDialogStore } from "@/stores/dialogs";
import { useSearchStore } from "@/stores/search";
import { useUiStore } from "@/stores/ui";

const ICON = { size: 18, strokeWidth: 1.75 } as const;

export interface MainToolbarProps {
  doc: OpenDocument;
}

/** The main toolbar: sidebar toggle, document title, tool groups and window-level actions. */
export function MainToolbar({ doc }: MainToolbarProps) {
  const { t } = useTranslation();
  const sidebarOpen = useUiStore((s) => s.sidebarOpen);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);
  const close = useDocumentsStore((s) => s.close);
  const findOpen = useSearchStore((s) => s.findOpen);
  const openFind = useSearchStore((s) => s.openFind);
  const closeFind = useSearchStore((s) => s.closeFind);
  const showDialog = useDialogStore((s) => s.show);
  const group = useAnnotateStore((s) => s.group);
  const setGroup = useAnnotateStore((s) => s.setGroup);
  const history = useDocumentsStore((s) => s.history[doc.id]);
  const dirty = useDocumentsStore((s) => s.dirty[doc.id] ?? false);
  const saving = useDocumentsStore((s) => s.saving[doc.id] ?? false);
  const undo = useDocumentsStore((s) => s.undo);
  const redo = useDocumentsStore((s) => s.redo);
  const title = doc.info.title ?? doc.fileName;

  return (
    <nav
      aria-label={t("toolbar.label")}
      className="grid h-toolbar flex-none grid-cols-[1fr_auto_1fr] items-center gap-2 border-b border-line bg-surface px-2"
    >
      <div className="flex min-w-0 items-center gap-1">
        <IconButton
          label={t("sidebar.toggle")}
          shortcut="F4"
          icon={<PanelLeft {...ICON} />}
          active={sidebarOpen}
          onClick={toggleSidebar}
        />
        <IconButton
          label={t("find.label")}
          shortcut="Ctrl+F"
          icon={<Search {...ICON} />}
          active={findOpen}
          onClick={() => {
            if (findOpen) closeFind(doc.id);
            else openFind();
          }}
        />
        <span className="min-w-0 truncate px-2 text-body font-semibold" title={doc.path}>
          {title}
        </span>
      </div>
      <div role="tablist" aria-label={t("toolbar.groups")} className="flex gap-0.5">
        {(["view", "annotate", "organize", "forms"] as const).map((name) => (
          <button
            key={name}
            type="button"
            role="tab"
            aria-selected={group === name}
            className={cn(
              "h-control cursor-pointer rounded-md border-0 px-3 text-body",
              group === name
                ? "bg-brand-soft font-semibold text-brand"
                : "bg-transparent font-medium text-ink-muted hover:bg-surface-sunken hover:text-ink",
            )}
            onClick={() => {
              setGroup(name);
            }}
          >
            {t(`toolbar.${name}`)}
          </button>
        ))}
      </div>
      <div className="flex items-center justify-end gap-1">
        <IconButton
          label={t("edit.undo")}
          shortcut="Ctrl+Z"
          icon={<Undo2 {...ICON} />}
          disabled={!history?.canUndo}
          onClick={() => void undo(doc.id)}
        />
        <IconButton
          label={t("edit.redo")}
          shortcut="Ctrl+Y"
          icon={<Redo2 {...ICON} />}
          disabled={!history?.canRedo}
          onClick={() => void redo(doc.id)}
        />
        <IconButton
          label={t("print.open")}
          shortcut="Ctrl+P"
          icon={<Printer {...ICON} />}
          onClick={() => {
            showDialog("print");
          }}
        />
        <IconButton
          label={t("settings.open")}
          shortcut="Ctrl+,"
          icon={<Settings {...ICON} />}
          onClick={() => {
            showDialog("settings");
          }}
        />
        <IconButton
          label={t("viewer.closeFile")}
          shortcut="Ctrl+W"
          icon={<X {...ICON} />}
          onClick={() => void close()}
        />
        <Button
          variant="primary"
          className="ml-1 rounded-r-none"
          disabled={!dirty || saving}
          onClick={() => void saveChanges(doc.id)}
        >
          {saving ? t("edit.saving") : t("edit.save")}
        </Button>
        <Menu
          align="end"
          trigger={
            <Button
              variant="primary"
              aria-label={t("edit.moreSaving")}
              title={t("edit.moreSaving")}
              className="-ml-[3px] rounded-l-none border-l-on-brand/40 px-1.5"
              disabled={saving}
            >
              <ChevronDown size={16} strokeWidth={1.75} aria-hidden />
            </Button>
          }
        >
          <MenuItem shortcut="Ctrl+Shift+S" onSelect={() => void saveChangesAs(doc.id)}>
            {t("edit.saveAs")}
          </MenuItem>
        </Menu>
      </div>
    </nav>
  );
}
