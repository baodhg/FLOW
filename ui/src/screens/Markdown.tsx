import { createElement, Fragment, useMemo } from "react";
import type { ReactNode } from "react";
import { Lexer } from "marked";
import type { MarkedToken, Token } from "marked";

const TEXT_LIMIT = 65_536;

export function renderTokens(tokens: Token[], isLinked = false): ReactNode {
  return tokens.map((token, index) => <Fragment key={index}>{renderToken(token as MarkedToken, isLinked)}</Fragment>);
}

function tableWidth(line: string) {
  const cells = line.trim().replace(/\\[\\|]/g, "_").replace(/^\||\|$/g, "");
  return cells.split("|").length;
}

function renderToken(token: MarkedToken, isLinked: boolean): ReactNode {
  switch (token.type) {
    case "space": return null;
    case "heading": return createElement(`h${token.depth}`, null, renderTokens(token.tokens, isLinked));
    case "paragraph": return <p>{renderTokens(token.tokens, isLinked)}</p>;
    case "blockquote": return <blockquote>{renderTokens(token.tokens, isLinked)}</blockquote>;
    case "strong": return <strong>{renderTokens(token.tokens, isLinked)}</strong>;
    case "em": return <em>{renderTokens(token.tokens, isLinked)}</em>;
    case "del": return <del>{renderTokens(token.tokens, isLinked)}</del>;
    case "codespan": return <code>{token.text}</code>;
    case "code": return <>{token.lang && <small>{token.lang}</small>}<pre><code>{token.text}</code></pre></>;
    case "hr": return <hr />;
    case "br": return <br />;
    case "text": return token.tokens ? renderTokens(token.tokens, isLinked) : token.text;
    case "escape": return token.text;
    case "list": return token.ordered ? <ol start={Number(token.start)}>{renderTokens(token.items, isLinked)}</ol> : <ul>{renderTokens(token.items, isLinked)}</ul>;
    case "list_item": return <li className={token.task ? "md-task" : undefined}>{renderTokens(token.tokens, isLinked)}</li>;
    case "table":
      if (token.raw.split("\n").some((line) => tableWidth(line) > token.header.length)) {
        return <pre>{token.raw}</pre>;
      }
      return (
        <table>
          <thead><tr>{token.header.map((cell, index) => <th key={index}>{renderTokens(cell.tokens, isLinked)}</th>)}</tr></thead>
          <tbody>{token.rows.map((row, index) => <tr key={index}>{row.map((cell, at) => <td key={at}>{renderTokens(cell.tokens, isLinked)}</td>)}</tr>)}</tbody>
        </table>
      );
    case "checkbox": return <input type="checkbox" checked={token.checked} disabled />;
    case "link": return isLinked ? <span className="md-link" data-tip={token.href}>{renderTokens(token.tokens, isLinked)}</span> : token.raw;
    default: return token.raw;
  }
}

function renderText(text: string) {
  try {
    if (text.length <= TEXT_LIMIT) return renderTokens(Lexer.lex(text, { breaks: true, gfm: true }), true);
  } catch {
    return <pre>{text}</pre>;
  }
  return <pre>{text}</pre>;
}

export function Markdown({ text }: { text: string }) {
  return <div className="md-text">{useMemo(() => renderText(text), [text])}</div>;
}
