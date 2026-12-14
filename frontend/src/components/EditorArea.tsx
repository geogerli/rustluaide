import { useMemo } from "react";
import { FileCode2, Plus, X } from "lucide-react";
import { useAppStore } from "../store";
import CodeEditor from "./CodeEditor";
import Welcome from "./Welcome";

function sourceToRelative(source: string, workspace?: string): string {
  const normalized = source.replace(/\\/g, "/");
  if (workspace) {
    const root = workspace.replace(/\\/g, "/").replace(/\/$/, "");
    if (normalized.startsWith(root + "/")) return normalized.slice(root.length + 1);
  }
  return normalized.replace(/^\.\//, "");
}

export default function EditorArea() {
  const tabs = useAppStore((s) => s.tabs);
  const activePath = useAppStore((s) => s.activePath);
  const reveal = useAppStore((s) => s.reveal);
  const breakpoints = useAppStore((s) => s.breakpoints);
  const settings = useAppStore((s) => s.settings);
  const debug = useAppStore((s) => s.debug);
  const debugMode = useAppStore((s) => s.debugMode);
  const setActive = useAppStore((s) => s.setActive);
  const closeTab = useAppStore((s) => s.closeTab);
  const setPalette = useAppStore((s) => s.setPalette);
  const toggleBreakpoint = useAppStore((s) => s.toggleBreakpoint);
  const saveActive = useAppStore((s) => s.saveActive);
  const setCursor = useAppStore((s) => s.setCursor);
  const updateContent = useAppStore((s) => s.updateContent);
  const setProblems = useAppStore((s) => s.setProblems);

  const activeTab = tabs.find((tab) => tab.path === activePath) ?? null;

  const execLines = useMemo(() => {
    const map: Record<string, number> = {};
    if (!debug.paused) return map;
    const frame = debug.frames[debug.selectedFrame] ?? debug.frames[0];
    if (!frame) return map;
    const rel = sourceToRelative(frame.source, settings?.workspace);
    map[rel] = frame.line;
    return map;
  }, [debug.paused, debug.frames, debug.selectedFrame, settings?.workspace]);

  const crumbs = activeTab ? activeTab.path.split("/") : [];

  return (
    <div className="editor-area">
      {tabs.length > 0 && (
        <div className="editor-tabs">
          <div className="editor-tabs-scroll">
            {tabs.map((tab) => {
              const active = tab.path === activePath;
              return (
                <div
                  key={tab.path}
                  className={`editor-tab${active ? " active" : ""}${tab.dirty ? " dirty" : ""}`}
                  onMouseDown={(event) => {
                    if (event.button === 1) {
                      event.preventDefault();
                      closeTab(tab.path);
                    } else {
                      setActive(tab.path);
                    }
                  }}
                  onAuxClick={(event) => {
                    if (event.button === 1) closeTab(tab.path);
                  }}
                  title={tab.path}
                >
                  <FileCode2 size={13} className="tab-icon" />
                  <span className="tab-name">{tab.name}</span>
                  {tab.dirty && <span className="tab-dirty" />}
                  <button
                    className="tab-close"
                    onClick={(event) => {
                      event.stopPropagation();
                      closeTab(tab.path);
                    }}
                    title="Close (Ctrl+W)"
                  >
                    <X size={12} />
                  </button>
                </div>
              );
            })}
          </div>
          <button
            className="tab-action"
            title="Open file (Ctrl+P)"
            onClick={() => setPalette("files")}
          >
            <Plus size={15} />
          </button>
        </div>
      )}

      {tabs.length > 0 && activeTab && (
        <div className="breadcrumbs">
          <span className="crumb-root">
            {settings?.workspace.split("/").filter(Boolean).pop() ?? "workspace"}
          </span>
          {crumbs.slice(0, -1).map((part, index) => (
            <span key={index} className="crumb">
              <span className="crumb-sep">/</span>
              {part}
            </span>
          ))}
          <span className="crumb current">
            <span className="crumb-sep">/</span>
            {crumbs[crumbs.length - 1]}
          </span>
          <span className="breadcrumb-spacer" />
          <span className={`engine-badge ${debugMode}`}>
            {debugMode === "luajit" ? "LuaJIT" : "Lua 5.4"}
          </span>
        </div>
      )}

      <div className="editor-panes">
        {tabs.length === 0 ? (
          <Welcome />
        ) : (
          tabs.map((tab) => (
            <div
              key={`${tab.path}:${tab.rev}`}
              className={`editor-pane${tab.path === activePath ? " active" : ""}`}
            >
              <CodeEditor
                tab={tab}
                active={tab.path === activePath}
                breakpoints={breakpoints[tab.path] ?? []}
                execLine={execLines[tab.path] ?? null}
                reveal={reveal}
                onToggleBreakpoint={(line) => void toggleBreakpoint(tab.path, line)}
                onSave={() => void saveActive()}
                onCursor={(line, column) => setCursor(line, column)}
                onChange={(content) => updateContent(tab.path, content)}
                onProblems={(problems) => {
                  if (tab.path === useAppStore.getState().activePath) setProblems(problems);
                }}
              />
            </div>
          ))
        )}
      </div>
    </div>
  );
}
