import { Ellipsis } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/Menu";
import { useAnnotationName } from "@/features/annotate/useAnnotationName";
import { cn } from "@/lib/cn";
import type { Comment } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { goToAnnotation, replyTo, setStatus } from "./commentActions";
import { CommentIcon } from "./CommentIcon";
import { CommentReply } from "./CommentReply";
import { CommentStatus } from "./CommentStatus";
import { CommentTime } from "./CommentTime";
import { ReplyField } from "./ReplyField";

export interface CommentCardProps {
  docId: number;
  comment: Comment;
}

/** One comment with its quote, text, status and replies. A click shows it on its page. */
export function CommentCard({ docId, comment }: CommentCardProps) {
  const { t } = useTranslation();
  const { annotation, quote, replies, status } = comment;
  const { id, page, contents, author, editable } = annotation;
  const name = useAnnotationName(annotation.kind);
  const selected = useAnnotateStore((s) => s.selected?.docId === docId && s.selected.id === id);
  const remove = useAnnotateStore((s) => s.remove);
  const [replying, setReplying] = useState(false);
  const resolved = status === "Completed";
  const showActions = selected || contents !== "" || replies.length > 0 || status !== null;

  return (
    <li
      data-comment={id}
      className={cn(
        "flex flex-col gap-2 rounded-lg border bg-surface p-3",
        selected ? "border-brand outline-1 outline-brand" : "border-line",
      )}
    >
      <button
        type="button"
        aria-pressed={selected}
        className="flex w-full cursor-pointer flex-col gap-1.5 rounded-sm border-0 bg-transparent p-0 text-left text-body text-ink"
        onClick={() => {
          goToAnnotation(docId, annotation);
        }}
      >
        <span className="flex w-full items-center gap-2">
          <CommentIcon annotation={annotation} />
          <span className="min-w-0 flex-1 truncate font-semibold">{name}</span>
          <CommentTime modified={annotation.modified} />
        </span>
        {author ? <span className="text-caption text-ink-muted">{author}</span> : null}
        {quote ? (
          <span className="line-clamp-3 text-ink-muted">{t("comments.quote", { quote })}</span>
        ) : null}
        {contents ? (
          <span className="line-clamp-6 break-words whitespace-pre-wrap">{contents}</span>
        ) : null}
      </button>
      {status ? <CommentStatus status={status} /> : null}
      {replies.length > 0 ? (
        <ul aria-label={t("comments.replies")} className="m-0 flex list-none flex-col gap-2 p-0">
          {replies.map((reply) => (
            <CommentReply key={reply.id} docId={docId} reply={reply} />
          ))}
        </ul>
      ) : null}
      {replying ? (
        <ReplyField
          onSend={(text) => {
            setReplying(false);
            void replyTo(docId, annotation, text);
          }}
          onCancel={() => {
            setReplying(false);
          }}
        />
      ) : showActions ? (
        <div className="-mx-1.5 flex items-center">
          <Button
            size="sm"
            variant="ghost"
            onClick={() => {
              setReplying(true);
            }}
          >
            {t("comments.reply")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            onClick={() => void setStatus(docId, annotation, resolved ? "None" : "Completed")}
          >
            {t(resolved ? "comments.reopen" : "comments.resolve")}
          </Button>
          <span className="flex-1" />
          <Menu
            align="end"
            trigger={
              <IconButton
                size="sm"
                label={t("comments.more", { name })}
                icon={<Ellipsis size={16} strokeWidth={1.75} />}
              />
            }
          >
            <MenuItem
              checked={status === "Accepted"}
              onSelect={() => void setStatus(docId, annotation, "Accepted")}
            >
              {t("comments.accept")}
            </MenuItem>
            <MenuItem
              checked={status === "Rejected"}
              onSelect={() => void setStatus(docId, annotation, "Rejected")}
            >
              {t("comments.reject")}
            </MenuItem>
            <MenuItem
              disabled={status === null}
              onSelect={() => void setStatus(docId, annotation, "None")}
            >
              {t("comments.clearStatus")}
            </MenuItem>
            <MenuSeparator />
            <MenuItem disabled={!editable} onSelect={() => void remove({ docId, page, id })}>
              {t("comments.delete")}
            </MenuItem>
          </Menu>
        </div>
      ) : null}
    </li>
  );
}
