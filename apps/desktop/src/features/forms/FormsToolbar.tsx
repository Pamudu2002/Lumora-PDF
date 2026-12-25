import {
  ChevronDown,
  CircleDot,
  Ellipsis,
  FileInput,
  List,
  MousePointer2,
  PencilRuler,
  RectangleEllipsis,
  ScanSearch,
  SlidersHorizontal,
  SquareCheck,
  SquareChevronDown,
  TextCursorInput,
  type LucideIcon,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/Menu";
import { FIELD_TOOLS, fillablePlaces, type FieldTool } from "@/lib/formFields";
import type { OpenDocument } from "@/lib/ipc";
import { useDialogStore } from "@/stores/dialogs";
import { useFormsStore } from "@/stores/forms";
import { useUiStore } from "@/stores/ui";
import {
  DATA_FORMATS,
  activeField,
  changeForm,
  exportData,
  findFields,
  importData,
} from "./formActions";
import { FieldProgress } from "./FieldProgress";

const ICON = { size: 18, strokeWidth: 1.75 } as const;
const SMALL_ICON = { size: 16, strokeWidth: 1.75, "aria-hidden": true } as const;

const TOOL_ICONS: Record<FieldTool, LucideIcon> = {
  text: TextCursorInput,
  checkBox: SquareCheck,
  radio: CircleDot,
  dropdown: SquareChevronDown,
  list: List,
};

export interface FormsToolbarProps {
  doc: OpenDocument;
}

/** The secondary toolbar of the Forms group: filling in, designing and exchanging data. */
export function FormsToolbar({ doc }: FormsToolbarProps) {
  const { t } = useTranslation();
  const highlight = useUiStore((s) => s.highlightFields);
  const toggleHighlight = useUiStore((s) => s.toggleHighlightFields);
  const propertiesOpen = useUiStore((s) => s.propertiesOpen);
  const setPropertiesOpen = useUiStore((s) => s.setPropertiesOpen);
  const show = useDialogStore((s) => s.show);
  const form = useFormsStore((s) => s.forms[doc.id]);
  const designing = useFormsStore((s) => s.designing);
  const setDesigning = useFormsStore((s) => s.setDesigning);
  const tool = useFormsStore((s) => s.tool);
  const setTool = useFormsStore((s) => s.setTool);
  const active = useFormsStore((s) => s.active?.docId === doc.id);
  const empty = !form || form.fields.length === 0;
  const nothingToFill = !form || fillablePlaces(form).length === 0;
  const onActive = (type: "reset" | "clear") => () => {
    const field = activeField(doc.id);
    if (field !== null) void changeForm(doc.id, type, [field]);
  };

  return (
    <div
      role="toolbar"
      aria-label={t("forms.label")}
      className="flex h-subtoolbar flex-none items-center gap-0.5 border-b border-line bg-surface px-2"
    >
      <Button size="sm" variant="ghost" pressed={highlight} onClick={toggleHighlight}>
        <RectangleEllipsis {...SMALL_ICON} />
        {t("forms.highlight")}
      </Button>
      <Button
        size="sm"
        variant="ghost"
        pressed={designing}
        onClick={() => {
          setDesigning(!designing);
        }}
      >
        <PencilRuler {...SMALL_ICON} />
        {t("forms.design")}
      </Button>
      <Divider />
      {designing ? (
        <>
          <IconButton
            label={t("forms.select")}
            icon={<MousePointer2 {...ICON} />}
            active={tool === null}
            onClick={() => {
              setTool(null);
            }}
          />
          {FIELD_TOOLS.map((name) => {
            const Icon = TOOL_ICONS[name];
            return (
              <IconButton
                key={name}
                label={t(`forms.add.${name}`)}
                icon={<Icon {...ICON} />}
                active={tool === name}
                onClick={() => {
                  setTool(name);
                }}
              />
            );
          })}
          <Divider />
        </>
      ) : null}
      <Button size="sm" variant="ghost" onClick={() => void findFields(doc)}>
        <ScanSearch {...SMALL_ICON} />
        {t("forms.find")}
      </Button>
      <Menu
        trigger={
          <Button size="sm" variant="ghost">
            <FileInput {...SMALL_ICON} />
            {t("forms.data")}
            <ChevronDown {...SMALL_ICON} />
          </Button>
        }
      >
        <MenuItem disabled={nothingToFill} onSelect={() => void importData(doc)}>
          {t("forms.import")}
        </MenuItem>
        <MenuItem
          disabled={nothingToFill}
          onSelect={() => {
            show("fillCopies");
          }}
        >
          {t("forms.fillCopies")}
        </MenuItem>
        <MenuSeparator />
        {DATA_FORMATS.map((format) => (
          <MenuItem key={format} disabled={empty} onSelect={() => void exportData(doc, format)}>
            {t("forms.exportAs", { format: t(`forms.formats.${format}`) })}
          </MenuItem>
        ))}
      </Menu>
      <Menu
        trigger={
          <Button size="sm" variant="ghost">
            <Ellipsis {...SMALL_ICON} />
            {t("forms.more")}
          </Button>
        }
      >
        <MenuItem disabled={!active || nothingToFill} onSelect={onActive("clear")}>
          {t("forms.clearField")}
        </MenuItem>
        <MenuItem disabled={!active || nothingToFill} onSelect={onActive("reset")}>
          {t("forms.resetField")}
        </MenuItem>
        <MenuSeparator />
        <MenuItem disabled={nothingToFill} onSelect={() => void changeForm(doc.id, "clear")}>
          {t("forms.clear")}
        </MenuItem>
        <MenuItem disabled={nothingToFill} onSelect={() => void changeForm(doc.id, "reset")}>
          {t("forms.reset")}
        </MenuItem>
        <MenuItem disabled={empty} onSelect={() => void changeForm(doc.id, "flatten")}>
          {t("forms.flatten")}
        </MenuItem>
      </Menu>
      <span className="mx-2 min-w-0 flex-1 truncate text-right text-label text-ink-muted">
        {designing ? t(`forms.hints.${tool ?? "select"}`) : <FieldProgress docId={doc.id} />}
      </span>
      {designing ? (
        <IconButton
          label={t("annotate.properties")}
          icon={<SlidersHorizontal {...ICON} />}
          active={propertiesOpen}
          onClick={() => {
            setPropertiesOpen(!propertiesOpen);
          }}
        />
      ) : null}
    </div>
  );
}

function Divider() {
  return <span aria-hidden className="mx-1.5 h-5 w-px flex-none bg-line" />;
}
