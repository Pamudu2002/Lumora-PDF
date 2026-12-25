import { ChevronDown, ChevronUp, FileText, GripVertical, Image, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { TextField } from "@/components/ui/TextField";
import { cn } from "@/lib/cn";
import { folderLabel } from "@/lib/format";
import { useMergeStore, type MergeItem } from "@/stores/merge";

const ICON = { size: 16, strokeWidth: 1.75, "aria-hidden": true } as const;

export interface MergeRowProps {
  item: MergeItem;
  index: number;
  count: number;
  dragged: boolean;
  onGrab: () => void;
}

/** One file of a merge: what it is, its password if it needs one, and its place in the order. */
export function MergeRow({ item, index, count, dragged, onGrab }: MergeRowProps) {
  const { t } = useTranslation();
  const move = useMergeStore((s) => s.move);
  const remove = useMergeStore((s) => s.remove);
  const unlock = useMergeStore((s) => s.unlock);
  const [password, setPassword] = useState("");
  const name = item.fileName;
  const locked = item.state === "locked" || item.state === "wrongPassword";
  const Icon = item.isPicture ? Image : FileText;

  return (
    <li
      className={cn(
        "flex flex-col gap-2 rounded-md border bg-surface px-2 py-1.5",
        dragged ? "border-brand shadow-popover" : "border-line",
      )}
    >
      <div className="flex items-center gap-2">
        <span
          aria-hidden
          data-merge-grip
          className="flex-none cursor-grab touch-none text-ink-muted"
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            onGrab();
            // The list follows the pointer, also outside of it.
            e.currentTarget.closest("ol")?.setPointerCapture(e.pointerId);
          }}
        >
          <GripVertical {...ICON} />
        </span>
        <Icon {...ICON} className="flex-none text-brand" />
        <span className="flex min-w-0 flex-1 flex-col" title={item.path}>
          <span className="truncate text-body font-medium">{name}</span>
          <span className="truncate text-caption text-ink-muted">
            {item.docId === null ? folderLabel(item.path) : t("merge.openTab")}
          </span>
        </span>
        <span
          className={cn(
            "flex-none text-label",
            item.state === "unreadable" ? "text-danger" : "text-ink-muted",
          )}
        >
          {item.state === "ready"
            ? item.isPicture
              ? t("merge.picture")
              : t("viewer.pageCount", { count: item.pageCount })
            : null}
          {item.state === "reading" ? t("merge.reading") : null}
          {item.state === "unreadable" ? t("merge.unreadable") : null}
        </span>
        <IconButton
          size="sm"
          label={t("merge.moveUp", { name })}
          icon={<ChevronUp {...ICON} />}
          disabled={index === 0}
          onClick={() => {
            move(item.key, index - 1);
          }}
        />
        <IconButton
          size="sm"
          label={t("merge.moveDown", { name })}
          icon={<ChevronDown {...ICON} />}
          disabled={index === count - 1}
          onClick={() => {
            move(item.key, index + 1);
          }}
        />
        <IconButton
          size="sm"
          label={t("merge.remove", { name })}
          icon={<X {...ICON} />}
          onClick={() => {
            remove(item.key);
          }}
        />
      </div>
      {locked ? (
        <form
          className="flex items-start gap-2 pb-1 pl-6"
          onSubmit={(e) => {
            e.preventDefault();
            unlock(item.key, password);
          }}
        >
          <div className="flex-1">
            <TextField
              label={t("merge.locked", { name })}
              type="password"
              placeholder={t("merge.passwordPlaceholder")}
              value={password}
              error={item.state === "wrongPassword" ? t("merge.wrongPassword") : null}
              onValueChange={setPassword}
            />
          </div>
          <Button type="submit" className="mt-[22px]">
            {t("merge.unlock")}
          </Button>
        </form>
      ) : null}
    </li>
  );
}
