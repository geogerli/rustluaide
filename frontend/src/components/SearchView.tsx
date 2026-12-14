import { useEffect } from "react";
import { Search } from "lucide-react";
import { useAppStore } from "../store";

export default function SearchView() {
  const query = useAppStore((s) => s.searchQuery);
  const hits = useAppStore((s) => s.searchHits);
  const search = useAppStore((s) => s.search);
  const setSearchQuery = useAppStore((s) => s.setSearchQuery);
  const openFile = useAppStore((s) => s.openFile);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void search(query);
    }, 320);
    return () => window.clearTimeout(timer);
  }, [query, search]);

  const grouped = hits.reduce<Record<string, typeof hits>>((acc, hit) => {
    (acc[hit.path] ??= []).push(hit);
    return acc;
  }, {});

  return (
    <div className="side-view">
      <div className="side-header">
        <span>Search</span>
      </div>
      <div className="search-box-wrap">
        <Search size={14} />
        <input
          autoFocus
          className="search-box"
          placeholder="Search across workspace"
          value={query}
          onChange={(event) => setSearchQuery(event.target.value)}
        />
      </div>
      <div className="side-content">
        {query.trim().length >= 2 && hits.length === 0 && (
          <div className="side-empty">No matches for “{query}”.</div>
        )}
        {Object.entries(grouped).map(([path, fileHits]) => (
          <div key={path} className="search-file">
            <div className="search-file-name" title={path}>
              {path}
              <span>{fileHits.length}</span>
            </div>
            {fileHits.map((hit) => (
              <button
                key={`${hit.path}:${hit.line}`}
                className="search-hit"
                onClick={() => void openFile(hit.path, hit.line)}
              >
                <span className="search-line">{hit.line}</span>
                <span className="search-preview">{highlight(hit.preview, query)}</span>
              </button>
            ))}
          </div>
        ))}
        {query.trim().length < 2 && (
          <div className="side-empty">
            Type at least two characters. Results update as you type.
          </div>
        )}
      </div>
    </div>
  );
}

function highlight(text: string, query: string) {
  if (!query) return text;
  const index = text.toLowerCase().indexOf(query.toLowerCase());
  if (index < 0) return text;
  return (
    <>
      {text.slice(0, index)}
      <mark>{text.slice(index, index + query.length)}</mark>
      {text.slice(index + query.length)}
    </>
  );
}
