import { RefreshCw, SearchCode } from "lucide-react";
import { useAppStore } from "../store";

export default function ReferencesView() {
  const references = useAppStore((s) => s.references);
  const symbol = useAppStore((s) => s.referencesSymbol);
  const openFile = useAppStore((s) => s.openFile);
  const findReferences = useAppStore((s) => s.findReferences);

  const grouped = references.reduce<Record<string, typeof references>>((acc, hit) => {
    (acc[hit.path] ??= []).push(hit);
    return acc;
  }, {});

  return (
    <div className="side-view">
      <div className="side-header">
        <span>Find References</span>
        <div className="side-actions">
          <button title="Refresh" onClick={() => void findReferences()}>
            <RefreshCw size={14} />
          </button>
        </div>
      </div>
      <div className="references-symbol" title={symbol}>
        <SearchCode size={13} />
        {symbol || "Place the caret on a symbol and press Alt+F7"}
      </div>
      <div className="side-content">
        {references.length === 0 && (
          <div className="side-empty">
            No results. Use <kbd>Alt+F7</kbd>, the command palette or the editor
            context menu to find usages of a symbol.
          </div>
        )}
        {Object.entries(grouped).map(([path, hits]) => (
          <div key={path} className="search-file">
            <div className="search-file-name" title={path}>
              {path}
              <span>{hits.length}</span>
            </div>
            {hits.map((hit) => (
              <button
                key={`${hit.path}:${hit.line}:${hit.column}`}
                className="search-hit"
                onClick={() => void openFile(hit.path, hit.line)}
              >
                <span className="search-line">{hit.line}</span>
                <span className="search-preview">{hit.preview}</span>
              </button>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}
