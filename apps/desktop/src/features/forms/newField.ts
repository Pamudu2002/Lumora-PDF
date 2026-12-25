import type { FieldTool } from "@/lib/formFields";
import { unusedName } from "@/lib/formFields";
import { i18n } from "@/i18n";
import type { FieldKind, FieldStyle, NewField, Point, Rect } from "@/lib/ipc";
import { MARK_COLOR_VALUES } from "@/lib/markColors";
import { useFormsStore } from "@/stores/forms";

/** Size of a field that is placed with a click, in points. */
export const FIELD_SIZES: Record<FieldTool, { width: number; height: number }> = {
  text: { width: 160, height: 22 },
  checkBox: { width: 14, height: 14 },
  radio: { width: 14, height: 14 },
  dropdown: { width: 160, height: 22 },
  list: { width: 160, height: 60 },
};
/** Text fields drawn at least this high take several lines. */
const SEVERAL_LINES = 40;
/** Text size of fields with several lines; other fields fit their text. */
const TEXT_SIZE = 11;

/** The box of a field placed with a click: around the point, but on the page. */
export function boxAt(tool: FieldTool, at: Point, page: { width: number; height: number }): Rect {
  const { width, height } = FIELD_SIZES[tool];
  const fit = (middle: number, size: number, max: number) =>
    Math.max(0, Math.min(max - size, middle - size / 2));
  return { x: fit(at.x, width, page.width), y: fit(at.y, height, page.height), width, height };
}

function kindOf(tool: FieldTool, rect: Rect): FieldKind {
  const options = [1, 2].map((number) => {
    const label = i18n.t("forms.newChoice", { number });
    return { value: label, label };
  });
  switch (tool) {
    case "text": {
      const multiline = rect.height >= SEVERAL_LINES;
      return { type: "text", multiline, password: false, comb: false, maxLength: null };
    }
    case "dropdown":
      return { type: "dropdown", options, editable: false };
    case "list":
      return { type: "list", options, multiple: false };
    default:
      return { type: tool };
  }
}

/** Adds the field that the tool in use makes. Radio buttons go on until the tool is put down, and
 * belong together; after other fields the tool is put down. */
export async function addField(
  docId: number,
  page: number,
  tool: FieldTool,
  rect: Rect,
): Promise<void> {
  const { forms, group, add } = useFormsStore.getState();
  const name = group ?? unusedName(forms[docId], i18n.t(`forms.names.${tool}`));
  const kind = kindOf(tool, rect);
  const style: FieldStyle = {
    font: "sans",
    fontSize: kind.type === "list" || (kind.type === "text" && kind.multiline) ? TEXT_SIZE : 0,
    align: "left",
    color: MARK_COLOR_VALUES.penBlack,
    border: MARK_COLOR_VALUES.penBlack,
    fill: null,
  };
  const field: NewField = { page, rect, name, label: null, kind, state: null, style };
  useFormsStore.setState(tool === "radio" ? { group: name } : { tool: null });
  await add(docId, [field]);
}
