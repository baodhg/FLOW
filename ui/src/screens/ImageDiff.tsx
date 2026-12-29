import { useCallback, useEffect, useRef, useState } from "react";
import { failureReason, readImage } from "../core";
import type { FileVersion, ShownImage } from "../core";
import { count, fileSize } from "../format";
import { useAnswer } from "./useReview";
import { t } from "../language";
import "./imageDiff.css";

interface Props {
  worktree: string;
  path: string;
  before: FileVersion | null;
  after: FileVersion | null;
  isSplit: boolean;
  version?: unknown;
}

export function ImageDiff({ isSplit, before, after, ...side }: Props) {
  return (
    <div className="im-diff" data-split={isSplit || undefined}>
      <Side {...side} label={t("before")} at={before} />
      <Side {...side} label={t("after")} at={after} />
    </div>
  );
}

function Side({ worktree, path, label, at, version }: { worktree: string; path: string; label: string; at: FileVersion | null; version?: unknown }) {
  const place = JSON.stringify(at);
  const ask = useCallback(() => readImage(worktree, path, JSON.parse(place) as FileVersion), [worktree, path, place, version]);
  const { data, failure } = useAnswer(at ? ask : undefined);
  const [kept, setKept] = useState<{ key: string; image: ShownImage | null }>();
  const key = JSON.stringify([worktree, path, place]);
  if (data !== undefined && (kept?.key !== key || kept.image?.base64 !== data?.base64)) setKept({ key, image: data });
  const image = at === null ? null : failure || kept?.key !== key ? undefined : kept.image;
  const canvas = useRef<HTMLCanvasElement>(null);
  const [drawn, setDrawn] = useState<{ image: ShownImage; size?: { width: number; height: number } }>();
  useEffect(() => {
    if (!image) return;
    let isCurrent = true;
    const blob = new Blob([Uint8Array.from(atob(image.base64), (letter) => letter.charCodeAt(0))], { type: image.media_type });
    createImageBitmap(blob).then((bitmap) => {
      const { width, height } = bitmap;
      const target = canvas.current;
      if (isCurrent && target) {
        target.width = width;
        target.height = height;
        target.getContext("2d")?.drawImage(bitmap, 0, 0);
        setDrawn({ image, size: { width, height } });
      }
      bitmap.close();
    }).catch(() => isCurrent && setDrawn({ image }));
    return () => {
      isCurrent = false;
    };
  }, [image]);
  const shown = image && drawn?.image === image ? drawn : undefined;
  const size = image && fileSize(image.bytes);
  const problem = failure ? failureReason(failure) : image === null ? t("noFile") : shown && !shown.size ? t("cannotDecodeTheImage") : undefined;
  return (
    <figure aria-label={label} aria-busy={!problem && !shown}>
      <figcaption>
        <b>{label}</b>
        {shown?.size && <span>{count(shown.size.width)} × {count(shown.size.height)}</span>}
        {size && <span>{size.value} {size.unit}</span>}
        {image?.media_type === "image/gif" && <span>{t("firstFrame")}</span>}
      </figcaption>
      {problem ? <p role={image === null ? undefined : "alert"}>{problem}</p> : <div><canvas ref={canvas} role="img" aria-label={`${path}, ${label.toLowerCase()}`} hidden={!shown} /></div>}
    </figure>
  );
}
