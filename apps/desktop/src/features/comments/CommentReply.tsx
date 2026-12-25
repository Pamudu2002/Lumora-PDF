import { Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import type { Annotation } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { CommentTime } from "./CommentTime";

/** One reply under a comment. */
export function CommentReply({ docId, reply }: { docId: number; reply: Annotation }) {
  const { t } = useTranslation();
  const remove = useAnnotateStore((s) => s.remove);
  const { id, page, author, contents, modified, editable } = reply;
  return (
    <li className="flex flex-col gap-0.5 border-l-2 border-line pl-2">
      <span className="flex items-center gap-1">
        <span className="min-w-0 flex-1 truncate text-caption text-ink-muted">
          {author ?? t("comments.noAuthor")}
        </span>
        <CommentTime modified={modified} />
        {editable ? (
          <IconButton
            size="sm"
            label={t("comments.deleteReply")}
            icon={<Trash2 size={16} strokeWidth={1.75} />}
            onClick={() => void remove({ docId, page, id })}
          />
        ) : null}
      </span>
      <span className="text-body break-words whitespace-pre-wrap text-ink">{contents}</span>
    </li>
  );
}
