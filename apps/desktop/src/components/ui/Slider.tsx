import { useState } from "react";

export interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  /** The value as text, e.g. "50%". */
  format: (value: number) => string;
  /** Called when the thumb is let go, not for every step on the way. */
  onValueCommit: (value: number) => void;
}

/** A labelled range slider showing its value. */
export function Slider({ label, value, min, max, step = 1, format, onValueCommit }: SliderProps) {
  const [draft, setDraft] = useState<number | null>(null);
  const shown = draft ?? value;
  const commit = () => {
    if (draft !== null && draft !== value) onValueCommit(draft);
    setDraft(null);
  };
  return (
    <label className="flex flex-col gap-1.5">
      <span className="flex items-center justify-between">
        <span className="text-label font-medium text-ink-muted">{label}</span>
        <span className="text-caption text-ink-muted tabular-nums">{format(shown)}</span>
      </span>
      <input
        type="range"
        aria-label={label}
        aria-valuetext={format(shown)}
        min={min}
        max={max}
        step={step}
        value={shown}
        className="m-0 w-full cursor-pointer accent-brand"
        onChange={(e) => {
          setDraft(Number(e.target.value));
        }}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
      />
    </label>
  );
}
