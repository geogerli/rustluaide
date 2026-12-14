import { RefreshCw, Braces, FunctionSquare, Variable } from "lucide-react";
import { useAppStore } from "../store";

export default function StructurePanel() {
  const symbols = useAppStore((s) => s.symbols);
  const activePath = useAppStore((s) => s.activePath);
  const refreshSymbols = useAppStore((s) => s.refreshSymbols);
  const openFile = useAppStore((s) => s.openFile);

  return (
    <div className="side-view">
      <div className="side-header">
        <span>Structure</span>
        <div className="side-actions">
          <button title="Refresh" onClick={() => void refreshSymbols()}>
            <RefreshCw size={14} />
          </button>
        </div>
      </div>
      <div className="side-content">
        {!activePath && <div className="side-empty">Open a Lua file to see its structure.</div>}
        {activePath && symbols.length === 0 && (
          <div className="side-empty">No symbols found in this file.</div>
        )}
        {symbols.map((symbol, index) => (
          <button
            key={`${symbol.name}:${symbol.line}:${index}`}
            className={`symbol-row kind-${symbol.kind}`}
            onClick={() => void openFile(symbol.file, symbol.line)}
            title={`${symbol.detail} — line ${symbol.line}`}
          >
            <span className="symbol-icon">
              {symbol.kind === "function" || symbol.kind === "method" ? (
                <FunctionSquare size={13} />
              ) : symbol.kind === "variable" ? (
                <Variable size={13} />
              ) : (
                <Braces size={13} />
              )}
            </span>
            <span className="symbol-name">{symbol.name}</span>
            <span className="symbol-line">{symbol.line}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
