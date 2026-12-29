import { useMemo } from "react";
import { Lexer } from "marked";
import { REQUEST_LIMIT } from "../agentWorkflow";
import type { buildRequestDocument } from "../agentWorkflow";
import { renderTokens } from "./Markdown";
import { t } from "../language";

function renderTask(task: string) {
  try {
    if (task.length <= REQUEST_LIMIT) return renderTokens(Lexer.lex(task));
  } catch {
    return <><p role="status">{t("cannotReadTheMarkdownShowingPlain")}</p><pre>{task}</pre></>;
  }
  return <><p role="status">{t("taskIsOverTheLimitShowing")}</p><pre>{task}</pre></>;
}

export function RequestDocument({ task, excerpts }: Pick<ReturnType<typeof buildRequestDocument>, "task" | "excerpts">) {
  const instruction = useMemo(() => renderTask(task), [task]);
  return (
    <article className="aw-document" aria-labelledby="aw-preview-title" tabIndex={0}>
      {instruction}
      {excerpts.map(({ heading, origin, notice, content, omissions }, index) => (
        <section key={index}>
          <strong>{heading}</strong>
          {origin && <small>{origin}</small>}
          <small>{notice}</small>
          <pre><code>{content}</code></pre>
          <small>{omissions}</small>
        </section>
      ))}
    </article>
  );
}
