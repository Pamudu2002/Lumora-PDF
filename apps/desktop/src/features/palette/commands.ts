import { openFileDialog } from "@/app/openFileDialog";
import { chooseTool } from "@/features/annotate/markSelection";
import { saveChanges, saveChangesAs } from "@/features/annotate/saveChanges";
import { TOOLS } from "@/features/annotate/tools";
import {
  DATA_FORMATS,
  changeForm,
  exportData,
  findFields,
  importData,
} from "@/features/forms/formActions";
import { startMerge } from "@/features/merge/startMerge";
import {
  choosePdfToInsert,
  choosePicturesToInsert,
  deletePages,
  duplicatePages,
  extractSelected,
  rotatePages,
} from "@/features/organize/pageActions";
import { selectAll } from "@/features/organize/selection";
import { i18n } from "@/i18n";
import { FIELD_TOOLS, fillablePlaces } from "@/lib/formFields";
import type { OpenDocument } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { useDialogStore, type AppDialog } from "@/stores/dialogs";
import { selectActiveDoc, useDocumentsStore } from "@/stores/documents";
import { useFormsStore } from "@/stores/forms";
import { useOrganizeStore } from "@/stores/organize";
import { useSearchStore } from "@/stores/search";
import { useSettingsStore } from "@/stores/settings";
import { useUiStore, type SidebarTab } from "@/stores/ui";
import { useViewerStore } from "@/stores/viewer";

/** Something that can be done from the command palette. */
export interface PaletteCommand {
  id: string;
  label: string;
  /** Where it is in the toolbars, shown next to the label. */
  group: string;
  shortcut?: string;
  run: () => void;
}

type Add = (id: string, label: string, run: () => void, shortcut?: string) => void;

/** Everything that can be done right now. */
export function availableCommands(): PaletteCommand[] {
  const commands: PaletteCommand[] = [];
  const inGroup =
    (group: string): Add =>
    (id, label, run, shortcut) => {
      commands.push({ id, label, group, run, ...(shortcut === undefined ? {} : { shortcut }) });
    };
  const doc = selectActiveDoc(useDocumentsStore.getState());
  addFileCommands(inGroup(i18n.t("palette.groups.file")), doc);
  if (doc) {
    addEditCommands(inGroup(i18n.t("palette.groups.edit")), doc);
    addViewCommands(inGroup(i18n.t("toolbar.view")), doc);
    addAnnotateCommands(inGroup(i18n.t("toolbar.annotate")), doc);
    addOrganizeCommands(inGroup(i18n.t("toolbar.organize")), doc);
    addFormCommands(inGroup(i18n.t("toolbar.forms")), doc);
  }
  addAppCommands(inGroup(i18n.t("app.name")));
  return commands;
}

const show = (dialog: AppDialog) => () => {
  useDialogStore.getState().show(dialog);
};

function addFileCommands(add: Add, doc: OpenDocument | null) {
  const { t } = i18n;
  add("open", t("home.openFile"), () => void openFileDialog(), "Ctrl+O");
  add("merge", t("merge.title"), () => {
    startMerge([], doc ?? undefined);
  });
  if (!doc) return;
  const { dirty, close } = useDocumentsStore.getState();
  if (dirty[doc.id]) add("save", t("edit.save"), () => void saveChanges(doc.id), "Ctrl+S");
  add("saveAs", t("edit.saveAs"), () => void saveChangesAs(doc.id), "Ctrl+Shift+S");
  add("print", t("print.open"), show("print"), "Ctrl+P");
  add("properties", t("properties.title"), show("properties"), "Ctrl+D");
  add("close", t("viewer.closeFile"), () => void close(doc.id), "Ctrl+W");
}

function addEditCommands(add: Add, doc: OpenDocument) {
  const { t } = i18n;
  const { history, undo, redo } = useDocumentsStore.getState();
  if (history[doc.id]?.canUndo) add("undo", t("edit.undo"), () => void undo(doc.id), "Ctrl+Z");
  if (history[doc.id]?.canRedo) add("redo", t("edit.redo"), () => void redo(doc.id), "Ctrl+Y");
  add("find", t("find.label"), useSearchStore.getState().openFind, "Ctrl+F");
}

function addViewCommands(add: Add, doc: OpenDocument) {
  const { t } = i18n;
  const { zoomStep, setZoom, setZoomMode, rotate, setLayout } = useViewerStore.getState();
  const { toggleSidebar, showSidebarTab } = useUiStore.getState();
  /** Shows the pages first, as the page grid has no zoom or layout. */
  const onPages = (run: () => void) => () => {
    const { group, setGroup } = useAnnotateStore.getState();
    if (group === "organize") setGroup("view");
    run();
  };
  const sidebar = (tab: SidebarTab) =>
    onPages(() => {
      showSidebarTab(tab);
    });
  add(
    "zoomIn",
    t("zoom.zoomIn"),
    onPages(() => {
      zoomStep(doc.id, 1);
    }),
    "Ctrl+=",
  );
  add(
    "zoomOut",
    t("zoom.zoomOut"),
    onPages(() => {
      zoomStep(doc.id, -1);
    }),
    "Ctrl+-",
  );
  add(
    "actualSize",
    t("zoom.actualSize"),
    onPages(() => {
      setZoom(doc.id, 1);
    }),
    "Ctrl+0",
  );
  add(
    "fitPage",
    t("zoom.fitPage"),
    onPages(() => {
      setZoomMode(doc.id, "fitPage");
    }),
    "Ctrl+1",
  );
  add(
    "fitWidth",
    t("zoom.fitWidth"),
    onPages(() => {
      setZoomMode(doc.id, "fitWidth");
    }),
    "Ctrl+2",
  );
  add(
    "turnRight",
    t("viewTools.rotateClockwise"),
    onPages(() => {
      rotate(doc.id, 1);
    }),
    "Ctrl+Shift+=",
  );
  add(
    "turnLeft",
    t("viewTools.rotateCounterclockwise"),
    onPages(() => {
      rotate(doc.id, -1);
    }),
    "Ctrl+Shift+-",
  );
  for (const layout of ["single", "continuous", "twoPage"] as const) {
    const label = `${t("viewTools.layout")}: ${t(`viewTools.${layout}`)}`;
    add(
      `layout.${layout}`,
      label,
      onPages(() => {
        setLayout(doc.id, layout);
      }),
    );
  }
  add("sidebar", t("sidebar.toggle"), onPages(toggleSidebar), "F4");
  add("thumbnails", t("sidebar.thumbnails"), sidebar("thumbnails"));
  add("outline", t("sidebar.outline"), sidebar("outline"));
  add("comments", t("comments.title"), sidebar("comments"));
  const { pageDarkMode, update } = useSettingsStore.getState();
  add("pageDarkMode", t("viewTools.pageDarkMode"), () => {
    update({ pageDarkMode: !pageDarkMode });
  });
}

function addAnnotateCommands(add: Add, doc: OpenDocument) {
  const { t } = i18n;
  const { setTool } = useAnnotateStore.getState();
  add(
    "tool.select",
    t("annotate.select"),
    () => {
      setTool(null);
    },
    "V",
  );
  for (const { tool, shortcut } of TOOLS) {
    add(
      `tool.${tool}`,
      t(`annotate.${tool}`),
      () => {
        chooseTool(doc.id, tool);
      },
      shortcut,
    );
  }
}

function addOrganizeCommands(add: Add, doc: OpenDocument) {
  const { t } = i18n;
  /** Runs something in the page grid, which it shows first. */
  const inGrid = (run: () => void) => () => {
    useAnnotateStore.getState().setGroup("organize");
    run();
  };
  const { setInsertion, select, selections } = useOrganizeStore.getState();
  add(
    "organize",
    t("home.organizeTitle"),
    inGrid(() => undefined),
  );
  add(
    "insertBlank",
    t("insertPages.blankTitle"),
    inGrid(() => {
      setInsertion({ kind: "blank" });
    }),
  );
  add(
    "insertPdf",
    t("insertPages.pdfTitle"),
    inGrid(() => void choosePdfToInsert()),
  );
  add(
    "insertPictures",
    t("insertPages.picturesTitle"),
    inGrid(() => void choosePicturesToInsert()),
  );
  add("split", t("split.title"), inGrid(show("split")));
  add("crop", t("crop.title"), inGrid(show("crop")));
  add("compress", t("compress.title"), inGrid(show("compress")));
  add(
    "selectAll",
    t("organize.selectAll"),
    inGrid(() => {
      select(doc.id, selectAll(doc.info.pageCount));
    }),
  );
  if ((selections[doc.id]?.pages.length ?? 0) === 0) return;
  add(
    "rotateLeft",
    t("organize.rotateSelectedLeft"),
    inGrid(() => void rotatePages(doc.id, -90)),
  );
  add(
    "rotateRight",
    t("organize.rotateSelectedRight"),
    inGrid(() => void rotatePages(doc.id, 90)),
  );
  add(
    "duplicate",
    t("organize.duplicateSelected"),
    inGrid(() => void duplicatePages(doc.id)),
  );
  add(
    "extract",
    t("organize.extractSelected"),
    inGrid(() => void extractSelected(doc)),
  );
  add(
    "deletePages",
    t("organize.deleteSelected"),
    inGrid(() => void deletePages(doc)),
    "Del",
  );
}

function addFormCommands(add: Add, doc: OpenDocument) {
  const { t } = i18n;
  /** Runs something in the Forms group, which it shows first. */
  const inForms = (run: () => void) => () => {
    useAnnotateStore.getState().setGroup("forms");
    run();
  };
  const { forms, setDesigning, setTool } = useFormsStore.getState();
  add(
    "forms.design",
    t("forms.design"),
    inForms(() => {
      setDesigning(true);
    }),
  );
  for (const tool of FIELD_TOOLS) {
    add(
      `forms.add.${tool}`,
      t(`forms.add.${tool}`),
      inForms(() => {
        setTool(tool);
      }),
    );
  }
  add(
    "forms.find",
    t("forms.find"),
    inForms(() => void findFields(doc)),
  );
  add("forms.highlight", t("forms.highlight"), useUiStore.getState().toggleHighlightFields);
  const form = forms[doc.id];
  if (!form || form.fields.length === 0) return;
  for (const format of DATA_FORMATS) {
    const label = t("forms.exportAs", { format: t(`forms.formats.${format}`) });
    add(`forms.export.${format}`, label, () => void exportData(doc, format));
  }
  add("forms.flatten", t("forms.flatten"), () => void changeForm(doc.id, "flatten"));
  if (fillablePlaces(form).length === 0) return;
  add("forms.import", t("forms.import"), () => void importData(doc));
  add("forms.fillCopies", t("forms.fillCopies"), inForms(show("fillCopies")));
  add("forms.clear", t("forms.clear"), () => void changeForm(doc.id, "clear"));
  add("forms.reset", t("forms.reset"), () => void changeForm(doc.id, "reset"));
}

function addAppCommands(add: Add) {
  const { t } = i18n;
  const { update } = useSettingsStore.getState();
  add("settings", t("settings.open"), show("settings"), "Ctrl+,");
  add("about", t("about.open"), show("about"));
  for (const theme of ["light", "dark", "system"] as const) {
    add(`theme.${theme}`, `${t("theme.label")}: ${t(`theme.${theme}`)}`, () => {
      update({ theme });
    });
  }
}
