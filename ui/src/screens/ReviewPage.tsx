import { SplitPane } from "../kit";
import type { DiffMode, SplitLayout } from "../kit";
import type { SendReviewRequest } from "../review";
import { DiffPanel } from "./DiffPanel";
import { ReviewNotice, ReviewProvider, readinessOf, useReview } from "./ReviewContext";
import { ReviewFilesPanel } from "./ReviewFilesPanel";
import type { ReviewSession } from "./useReviewNotes";

interface ReviewPageProps extends SplitProps {
  session: ReviewSession;
}

interface SplitProps {
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  split: SplitLayout;
  onSplit: (layout: SplitLayout) => void;
  onSend?: SendReviewRequest;
}

export function ReviewPage({ session, ...split }: ReviewPageProps) {
  return (
    <ReviewProvider session={session}>
      <ReviewSplit {...split} />
    </ReviewProvider>
  );
}

function ReviewSplit({ mode, onMode, split, onSplit, onSend }: SplitProps) {
  const readiness = readinessOf(useReview());
  if (readiness !== "ready") {
    return (
      <section className="overview app-start" aria-busy={readiness === "loading"}>
        <ReviewNotice />
      </section>
    );
  }
  return (
    <div className="rv-page">
      <SplitPane
        layout={split}
        onLayoutChange={onSplit}
        separatorLabel="Độ rộng hai cột"
        primary={<ReviewFilesPanel />}
        secondary={<DiffPanel mode={mode} onMode={onMode} onSend={onSend} />}
      />
    </div>
  );
}
