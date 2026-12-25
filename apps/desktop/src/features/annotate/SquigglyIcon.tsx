export interface SquigglyIconProps {
  size: number;
  strokeWidth: number;
}

/** A "U" over a wavy line, drawn like lucide's Underline (lucide has no squiggly underline). */
export function SquigglyIcon({ size, strokeWidth }: SquigglyIconProps) {
  return (
    <svg
      aria-hidden
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M7 3v6a5 5 0 0 0 10 0V3" />
      <path d="M4 20l2.7-3 2.6 3 2.7-3 2.7 3 2.6-3 2.7 3" />
    </svg>
  );
}
