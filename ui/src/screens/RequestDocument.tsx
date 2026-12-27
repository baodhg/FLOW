import { createElement, Fragment, useMemo } from "react";
import type { ReactNode } from "react";
import { Lexer } from "marked";
import type { MarkedToken, Token } from "marked";
import { REQUEST_LIMIT } from "../agentWorkflow";
import type { buildRequestDocument } from "../agentWorkflow";

function renderTokens(tokens: Token[]): ReactNode {
  return tokens.map((token, index) => <Fragment key={index}>{renderToken(token as MarkedToken)}</Fragment>);
}

function tableWidth(line: string) {
  const cells = line.trim().replace(/\\[\\|]/g, "_").replace(/^\||\|$/g, "");
  return cells.split("|").length;
}

function renderToken(token: MarkedToken): ReactNode {
  switch (token.type) {
    case "space": return null;
    case "heading": return createElement(`h${token.depth}`, null, renderTokens(token.tokens));
    case "paragraph": return <p>{renderTokens(token.tokens)}</p>;
    case "blockquote": return <blockquote>{renderTokens(token.tokens)}</blockquote>;
    case "strong": return <strong>{renderTokens(token.tokens)}</strong>;
    case "em": return <em>{renderTokens(token.tokens)}</em>;
    case "del": return <del>{renderTokens(token.tokens)}</del>;
    case "codespan": return <code>{token.text}</code>;
    case "code": return <>{token.lang && <small>{token.lang}</small>}<pre><code>{token.text}</code></pre></>;
    case "hr": return <hr />;
    case "br": return <br />;
    case "text": return token.tokens ? renderTokens(token.tokens) : token.text;
    case "escape": return token.text;
    case "list": return token.ordered ? <ol start={Number(token.start)}>{renderTokens(token.items)}</ol> : <ul>{renderTokens(token.items)}</ul>;
    case "list_item": return <li>{renderTokens(token.tokens)}</li>;
    case "table":
      if (token.raw.split("\n").some((line) => tableWidth(line) > token.header.length)) {
        return <pre>{token.raw}</pre>;
      }
      return (
        <table>
          <thead><tr>{token.header.map((cell, index) => <th key={index}>{renderTokens(cell.tokens)}</th>)}</tr></thead>
          <tbody>{token.rows.map((row, index) => <tr key={index}>{row.map((cell, at) => <td key={at}>{renderTokens(cell.tokens)}</td>)}</tr>)}</tbody>
        </table>
      );
    default: return token.raw;
  }
}

function renderTask(task: string) {
  try {
    if (task.length <= REQUEST_LIMIT) return renderTokens(Lexer.lex(task));
  } catch {
    return <><p role="status">Không đọc được Markdown. Đang hiện nguyên văn.</p><pre>{task}</pre></>;
  }
  return <><p role="status">Nhiệm vụ vượt giới hạn. Đang hiện nguyên văn.</p><pre>{task}</pre></>;
}

export function RequestDocument({ task, excerpts }: Pick<ReturnType<typeof buildRequestDocument>, "task" | "excerpts">) {
  const instruction = useMemo(() => renderTask(task), [task]);
  return (
    <article className="aw-document" aria-labelledby="aw-preview-title" tabIndex={0}>
      {instruction}
      {excerpts.map(({ heading, notice, content, omissions }, index) => (
        <section key={index}>
          <strong>{heading}</strong>
          <small>{notice}</small>
          <pre><code>{content}</code></pre>
          <small>{omissions}</small>
        </section>
      ))}
    </article>
  );
}
