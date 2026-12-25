interface CitationProps {
  path: string;
  line: number;
  selected: boolean;
  onSelect: () => void;
}

export function Citation({ path, line, selected, onSelect }: CitationProps) {
  const name = path.slice(path.lastIndexOf("/") + 1);
  return (
    <button type="button" className="fl-citation" data-tip={`${path}:${line}`} aria-pressed={selected} onClick={onSelect}>
      {`${name}:${line}`}
    </button>
  );
}
