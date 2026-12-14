import { useEffect, useState } from "react";
import { FolderPlus, Package, X } from "lucide-react";
import { api } from "../api";
import { useAppStore } from "../store";
import type { LuxInfo } from "../types";

export default function NewProjectDialog() {
  const open = useAppStore((s) => s.newProjectOpen);
  const setOpen = useAppStore((s) => s.setNewProjectOpen);
  const settings = useAppStore((s) => s.settings);
  const storeLux = useAppStore((s) => s.luxInfo);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const refreshLibraries = useAppStore((s) => s.refreshLibraries);
  const toast = useAppStore((s) => s.toast);
  const [lux, setLux] = useState<LuxInfo | null>(storeLux);
  const [busy, setBusy] = useState(false);
  const [output, setOutput] = useState("");
  const [form, setForm] = useState({
    parent: "",
    name: "my-lua-project",
    description: "A Lua project",
    license: "MIT",
    maintainer: "local",
    labels: "",
    luaVersions: ">=5.1",
    main: "src",
  });

  useEffect(() => {
    if (!open) return;
    setForm((current) => ({ ...current, parent: settings?.workspace ?? "" }));
    setLux(storeLux);
    setOutput("");
    void api.luxInfo().then(setLux).catch(() => undefined);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  if (!open) return null;

  const field = (key: keyof typeof form, value: string) =>
    setForm((current) => ({ ...current, [key]: value }));

  const create = async () => {
    const name = form.name.trim();
    const parent = form.parent.trim();
    if (!name || !parent) return;
    setBusy(true);
    setOutput("");
    try {
      const result = await api.createProject({
        parent,
        name,
        description: form.description.trim() || undefined,
        license: form.license.trim() || undefined,
        maintainer: form.maintainer.trim() || undefined,
        labels: form.labels.split(",").map((item) => item.trim()).filter(Boolean),
        luaVersions: form.luaVersions.trim() || undefined,
        main: form.main,
      });
      setOutput(result.output.trim());
      await updateSettings({ workspace: result.path });
      await refreshLibraries();
      setOpen(false);
      toast("success", `Created Lux project ${name}`);
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      setOutput(message);
      toast("error", `Project creation failed: ${message}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="modal-overlay" onMouseDown={() => setOpen(false)}>
      <div className="settings-dialog" onMouseDown={(event) => event.stopPropagation()}>
        <div className="dialog-header">
          <span className="dialog-title">New Project (Lux)</span>
          <button className="dialog-close" onClick={() => setOpen(false)}>
            <X size={16} />
          </button>
        </div>
        <div className="settings-body">
          <div className="lux-status">
            <Package size={14} />
            {`Built-in ${lux?.cli ?? "luaide lux"} ${lux?.version ?? ""} — no external lx needed${lux?.isLuxProject ? " · current workspace is a Lux project" : ""}`}
          </div>
          <div className="field-grid">
            <label className="field">
              <span>Parent directory</span>
              <input value={form.parent} onChange={(event) => field("parent", event.target.value)} />
            </label>
            <label className="field">
              <span>Project name</span>
              <input value={form.name} onChange={(event) => field("name", event.target.value)} />
            </label>
            <label className="field">
              <span>Description</span>
              <input value={form.description} onChange={(event) => field("description", event.target.value)} />
            </label>
            <label className="field">
              <span>License</span>
              <input value={form.license} onChange={(event) => field("license", event.target.value)} />
            </label>
            <label className="field">
              <span>Maintainer</span>
              <input value={form.maintainer} onChange={(event) => field("maintainer", event.target.value)} />
            </label>
            <label className="field">
              <span>Labels (comma separated)</span>
              <input value={form.labels} onChange={(event) => field("labels", event.target.value)} />
            </label>
            <label className="field">
              <span>Lua versions</span>
              <input value={form.luaVersions} onChange={(event) => field("luaVersions", event.target.value)} />
            </label>
            <label className="field">
              <span>Source layout</span>
              <select value={form.main} onChange={(event) => field("main", event.target.value)}>
                <option value="src">src/</option>
                <option value="lua">lua/</option>
              </select>
            </label>
          </div>
          <p className="settings-note">
            Runs the built-in <code>luaide lux new</code> in the parent directory and opens the new
            project as workspace. Its <code>.lux</code> dependencies appear under External Libraries.
          </p>
          {output && <pre className="lux-output">{output}</pre>}
        </div>
        <div className="dialog-footer">
          <button className="secondary" onClick={() => setOpen(false)}>Cancel</button>
          <button className="primary" onClick={() => void create()} disabled={busy || !form.name.trim()}>
            <FolderPlus size={13} /> {busy ? "Creating…" : "Create"}
          </button>
        </div>
      </div>
    </div>
  );
}
