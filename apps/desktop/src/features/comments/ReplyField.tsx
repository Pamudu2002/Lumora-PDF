import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";

export interface ReplyFieldProps {
  onSend: (text: string) => void;
  onCancel: () => void;
}

/** Writing a reply to a comment. */
export function ReplyField({ onSend, onCancel }: ReplyFieldProps) {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const send = () => {
    if (text.trim() !== "") onSend(text);
  };
  return (
    <div className="flex flex-col gap-2">
      <textarea
        autoFocus
        rows={2}
        aria-label={t("comments.replyText")}
        placeholder={t("comments.replyPlaceholder")}
        value={text}
        className="w-full resize-none rounded-md border border-line-strong bg-surface px-2 py-1.5 text-body text-ink outline-none focus:border-focus"
        onChange={(e) => {
          setText(e.target.value);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onCancel();
          } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
            e.preventDefault();
            send();
          }
        }}
      />
      <div className="flex justify-end gap-1">
        <Button size="sm" variant="ghost" onClick={onCancel}>
          {t("comments.cancel")}
        </Button>
        <Button size="sm" variant="primary" disabled={text.trim() === ""} onClick={send}>
          {t("comments.sendReply")}
        </Button>
      </div>
    </div>
  );
}
