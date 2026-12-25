import { useEffect, useId, useRef, useState } from "react";
import { useCommitOnLeave } from "./useCommitOnLeave";

export interface CommitFieldProps {
  label: string;
  value: string;
  multiline?: boolean;
  disabled?: boolean;
  placeholder?: string;
  /** True to move the cursor into the field; `onFocused` is called when it is there. */
  focus?: boolean;
  onFocused?: () => void;
  /** Called with the new text when the field is left, not for every key. */
  onCommit: (value: string) => void;
}

const FIELD =
  "w-full rounded-md border border-line-strong bg-surface px-3 text-body text-ink outline-none focus:border-focus disabled:opacity-45";

/** A labelled text field that hands over its text when the user is done typing. */
export function CommitField({
  label,
  value,
  multiline = false,
  disabled = false,
  placeholder,
  focus = false,
  onFocused,
  onCommit,
}: CommitFieldProps) {
  const id = useId();
  const field = useRef<HTMLTextAreaElement & HTMLInputElement>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft !== null && draft !== value) onCommit(draft);
    setDraft(null);
  };
  useCommitOnLeave(field, commit);

  useEffect(() => {
    if (!focus) return;
    field.current?.focus();
    onFocused?.();
  }, [focus, onFocused]);

  const props = {
    id,
    ref: field,
    value: draft ?? value,
    disabled,
    placeholder,
    onBlur: commit,
  };
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="text-label font-medium text-ink-muted">
        {label}
      </label>
      {multiline ? (
        <textarea
          {...props}
          rows={3}
          className={`${FIELD} resize-none py-2`}
          onChange={(e) => {
            setDraft(e.target.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape" || (e.key === "Enter" && (e.ctrlKey || e.metaKey))) {
              e.stopPropagation();
              e.currentTarget.blur();
            }
          }}
        />
      ) : (
        <input
          {...props}
          type="text"
          className={`${FIELD} h-control`}
          onChange={(e) => {
            setDraft(e.target.value);
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape" || e.key === "Enter") {
              e.stopPropagation();
              e.currentTarget.blur();
            }
          }}
        />
      )}
    </div>
  );
}
