import { useId, type InputHTMLAttributes, type Ref } from "react";
import { cn } from "@/lib/cn";

export interface TextFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "onChange"> {
  label: string;
  /** Keeps the label for screen readers only. */
  hideLabel?: boolean;
  /** What is wrong with the text, shown below. */
  error?: string | null;
  hint?: string;
  onValueChange: (value: string) => void;
  ref?: Ref<HTMLInputElement>;
}

/** A labelled one-line text field with room for a hint or an error. */
export function TextField({
  label,
  hideLabel = false,
  error,
  hint,
  onValueChange,
  className,
  ref,
  ...props
}: TextFieldProps) {
  const id = useId();
  const note = error ?? hint;
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <label
        htmlFor={id}
        className={hideLabel ? "sr-only" : "text-label font-medium text-ink-muted"}
      >
        {label}
      </label>
      <input
        ref={ref}
        id={id}
        type="text"
        aria-invalid={error ? true : undefined}
        aria-describedby={note ? `${id}-note` : undefined}
        className={cn(
          "h-control min-w-0 rounded-md border border-line-strong bg-surface px-3 text-body text-ink outline-none focus:border-focus disabled:opacity-45",
          error && "border-danger",
          className,
        )}
        onChange={(e) => {
          onValueChange(e.target.value);
        }}
        {...props}
      />
      {note ? (
        <p
          id={`${id}-note`}
          className={cn("m-0 text-caption", error ? "text-danger" : "text-ink-muted")}
        >
          {note}
        </p>
      ) : null}
    </div>
  );
}
