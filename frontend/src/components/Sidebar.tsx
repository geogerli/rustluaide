import { useRef, useState } from "react";
import { useAppStore } from "../store";
import ProjectTree from "./ProjectTree";
import SearchView from "./SearchView";
import VcsPanel from "./VcsPanel";
import DebugSidebar from "./DebugSidebar";
import StructurePanel from "./StructurePanel";
import ReferencesView from "./ReferencesView";

export default function Sidebar() {
  const sidebar = useAppStore((s) => s.sidebar);
  const visible = useAppStore((s) => s.sidebarVisible);
  const [width, setWidth] = useState(280);
  const drag = useRef<{ startX: number; startWidth: number } | null>(null);

  if (!visible) return null;

  const onMouseDown = (event: React.MouseEvent) => {
    drag.current = { startX: event.clientX, startWidth: width };
    const move = (moveEvent: MouseEvent) => {
      if (!drag.current) return;
      const next = drag.current.startWidth + moveEvent.clientX - drag.current.startX;
      setWidth(Math.max(200, Math.min(520, next)));
    };
    const up = () => {
      drag.current = null;
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  return (
    <aside className="sidebar" style={{ width }}>
      {sidebar === "project" && <ProjectTree />}
      {sidebar === "search" && <SearchView />}
      {sidebar === "vcs" && <VcsPanel />}
      {sidebar === "debug" && <DebugSidebar />}
      {sidebar === "structure" && <StructurePanel />}
      {sidebar === "references" && <ReferencesView />}
      <div className="sidebar-resizer" onMouseDown={onMouseDown} />
    </aside>
  );
}
