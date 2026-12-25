export interface ProgressBarProps {
  label: string;
  /** From 0 to 1; null while it isn't known. */
  value: number | null;
}

/** A thin bar showing how far work is. */
export function ProgressBar({ label, value }: ProgressBarProps) {
  const percent = value === null ? undefined : Math.round(value * 100);
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent}
      className="h-1.5 w-full overflow-hidden rounded-pill bg-surface-sunken"
    >
      <div
        className="h-full rounded-pill bg-brand transition-[width] duration-[120ms] ease-out"
        style={{ width: `${percent ?? 4}%` }}
      />
    </div>
  );
}
