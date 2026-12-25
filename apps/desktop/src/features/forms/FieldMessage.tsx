import type { Rect } from "@/lib/ipc";
import { cn } from "@/lib/cn";

/** Room a message needs below its field, in CSS px. */
const ROOM_PX = 64;

export interface FieldMessageProps {
  id: string;
  tone: "warning" | "danger";
  rect: Rect;
  page: { width: number; height: number };
  scale: number;
  children: string;
}

/** What is wrong with the text of a field, next to it and inside the page. */
export function FieldMessage({ id, tone, rect, page, scale, children }: FieldMessageProps) {
  const below = (page.height - rect.y - rect.height) * scale > ROOM_PX;
  const fromLeft = rect.x + rect.width / 2 < page.width / 2;
  return (
    <p
      id={id}
      role={tone === "danger" ? "alert" : "status"}
      className={cn(
        "absolute z-10 m-0 w-max max-w-72 rounded-md px-2 py-1 text-label text-ink shadow-popover",
        tone === "danger" ? "bg-danger-soft" : "bg-warning-soft",
        below ? "top-full mt-1.5" : "bottom-full mb-1.5",
        fromLeft ? "left-0" : "right-0",
      )}
    >
      {children}
    </p>
  );
}
