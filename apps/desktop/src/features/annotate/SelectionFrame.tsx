import type { Annotation } from "@/lib/ipc";
import { isResizable } from "@/stores/annotate";
import { FrameOutline } from "./FrameOutline";
import { HANDLES, frameOf } from "./geometry";
import { HandleKnob } from "./HandleKnob";
import type { PageFrame } from "./pagePoint";
import { redirected, resized } from "./resizing";

const CURSORS = ["nwse", "ns", "nesw", "ew", "nwse", "ns", "nesw", "ew"] as const;

export interface SelectionFrameProps {
  docId: number;
  annotation: Annotation;
  frame: PageFrame;
}

/** The outline of the selected annotation, with handles to resize it. */
export function SelectionFrame({ docId, annotation, frame }: SelectionFrameProps) {
  const { kind } = annotation;
  const box = frameOf(annotation);
  const shared = { docId, annotation, frame };
  if (kind.type === "line") {
    if (!isResizable(annotation)) return <FrameOutline rect={box} scale={frame.scale} />;
    return (
      <>
        {(["start", "end"] as const).map((end) => (
          <HandleKnob
            key={end}
            {...shared}
            at={kind[end]}
            cursor="crosshair"
            changes={(drag) => redirected(annotation, end, drag)}
          />
        ))}
      </>
    );
  }
  const handles = kind.type === "stamp" ? HANDLES.filter((h) => h.length === 2) : HANDLES;
  return (
    <>
      <FrameOutline rect={box} scale={frame.scale} />
      {isResizable(annotation)
        ? handles.map((handle) => (
            <HandleKnob
              key={handle}
              {...shared}
              at={{
                x:
                  box.x +
                  (handle.includes("w") ? 0 : handle.includes("e") ? box.width : box.width / 2),
                y:
                  box.y +
                  (handle.includes("n") ? 0 : handle.includes("s") ? box.height : box.height / 2),
              }}
              cursor={`${CURSORS[(HANDLES.indexOf(handle) + frame.rotation / 45) % 8] ?? "ew"}-resize`}
              changes={(drag) => resized(annotation, handle, drag)}
            />
          ))
        : null}
    </>
  );
}
