import { open } from "@tauri-apps/plugin-dialog";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/Menu";
import { getPictureSize } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { STAMPS } from "./tools";
import { TOOL_ICONS } from "./toolIcons";

/** Picture files the engine can turn into a stamp. */
const PICTURES = ["png", "jpg", "jpeg"];

/** The Stamp button: built-in stamps, or a picture. */
export function StampMenu({ docId }: { docId: number }) {
  const { t } = useTranslation();
  const setTool = useAnnotateStore((s) => s.setTool);
  const setStamp = useAnnotateStore((s) => s.setStamp);
  const stamp = useAnnotateStore((s) => s.stamp);
  const active = useAnnotateStore((s) => s.tool === "stamp");
  const Icon = TOOL_ICONS.stamp;

  const choosePicture = async () => {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("annotate.pictureFiles"), extensions: PICTURES }],
    });
    if (typeof path !== "string") return;
    try {
      const { width, height } = await getPictureSize(path);
      setStamp({ type: "picture", path, aspect: width / Math.max(1, height) });
      setTool("stamp");
    } catch {
      useDocumentsStore.getState().reportFailure(docId, t("editErrors.picture"));
    }
  };

  return (
    <Menu
      trigger={
        <IconButton
          label={t("annotate.stamp")}
          shortcut="S"
          icon={<Icon size={18} strokeWidth={1.75} />}
          active={active}
        />
      }
    >
      {STAMPS.map(({ name }) => (
        <MenuItem
          key={name}
          checked={stamp.type === "builtIn" && stamp.name === name}
          onSelect={() => {
            setStamp({ type: "builtIn", name });
            setTool("stamp");
          }}
        >
          {t(`annotate.stamps.${name}`)}
        </MenuItem>
      ))}
      <MenuSeparator />
      <MenuItem checked={stamp.type === "picture"} onSelect={() => void choosePicture()}>
        {t("annotate.choosePicture")}
      </MenuItem>
    </Menu>
  );
}
