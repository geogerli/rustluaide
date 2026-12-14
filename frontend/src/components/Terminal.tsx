import { useEffect, useRef } from "react";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { useAppStore } from "../store";

export default function Terminal({ visible }: { visible: boolean }) {
  const host = useRef<HTMLDivElement | null>(null);
  const termRef = useRef<XTerm | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const socketRef = useRef<WebSocket | null>(null);
  const retryRef = useRef<number | null>(null);
  const visibleRef = useRef(visible);
  visibleRef.current = visible;

  useEffect(() => {
    if (!host.current) return;
    const term = new XTerm({
      cursorBlink: true,
      cursorStyle: "bar",
      fontSize: 13,
      fontFamily:
        "'JetBrains Mono', 'Cascadia Code', 'Fira Code', 'SF Mono', Consolas, monospace",
      lineHeight: 1.25,
      scrollback: 8000,
      allowTransparency: true,
      theme: {
        background: "#1e1f22",
        foreground: "#bcbec4",
        cursor: "#e8e9ed",
        cursorAccent: "#1e1f22",
        selectionBackground: "#214283",
        black: "#1e1f22",
        red: "#f75464",
        green: "#57a64a",
        yellow: "#e0b454",
        blue: "#56a8f5",
        magenta: "#c77dbb",
        cyan: "#2aacb8",
        white: "#bcbec4",
        brightBlack: "#6f737a",
        brightRed: "#ff8a93",
        brightGreen: "#7bc96f",
        brightYellow: "#f0c674",
        brightBlue: "#7cb7f7",
        brightMagenta: "#d99ad0",
        brightCyan: "#5bc8cf",
        brightWhite: "#ffffff",
      },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(host.current);
    termRef.current = term;
    fitRef.current = fit;

    const state = useAppStore.getState();
    const active = state.tabs.find((tab) => tab.path === state.activePath);
    const cwd = active
      ? active.path.includes("/")
        ? active.path.slice(0, active.path.lastIndexOf("/"))
        : ""
      : "";

    const connect = () => {
      const protocol = window.location.protocol === "https:" ? "wss" : "ws";
      const socket = new WebSocket(
        `${protocol}://${window.location.host}/ws/term?cwd=${encodeURIComponent(cwd)}`,
      );
      socket.binaryType = "arraybuffer";
      socketRef.current = socket;
      socket.onopen = () => {
        term.writeln("\x1b[90mLuaIDE terminal — connected\x1b[0m");
        sendResize();
      };
      socket.onmessage = (event) => {
        if (typeof event.data === "string") {
          try {
            const message = JSON.parse(event.data);
            if (message.type === "error") term.writeln(`\x1b[31m${message.message}\x1b[0m`);
            else term.write(event.data);
          } catch {
            term.write(event.data);
          }
        } else if (event.data instanceof ArrayBuffer) {
          term.write(new Uint8Array(event.data));
        }
      };
      socket.onclose = () => {
        if (retryRef.current === null) {
          term.writeln("\x1b[90mdisconnected, reconnecting…\x1b[0m");
          retryRef.current = window.setTimeout(() => {
            retryRef.current = null;
            connect();
          }, 1500);
        }
      };
    };

    const sendResize = () => {
      const socket = socketRef.current;
      if (!socket || socket.readyState !== WebSocket.OPEN) return;
      if (!host.current || host.current.clientWidth < 20) return;
      try {
        fit.fit();
      } catch {
        return;
      }
      socket.send(
        JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }),
      );
    };

    term.onData((data) => {
      const socket = socketRef.current;
      if (socket?.readyState === WebSocket.OPEN) {
        socket.send(JSON.stringify({ type: "input", data }));
      }
    });

    const observer = new ResizeObserver(() => {
      if (visibleRef.current) sendResize();
    });
    observer.observe(host.current);
    connect();

    return () => {
      observer.disconnect();
      if (retryRef.current) window.clearTimeout(retryRef.current);
      socketRef.current?.close();
      term.dispose();
      termRef.current = null;
      fitRef.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!visible) return;
    const timer = window.setTimeout(() => {
      if (!host.current || host.current.clientWidth < 20) return;
      try {
        fitRef.current?.fit();
        const term = termRef.current;
        const socket = socketRef.current;
        if (term && socket?.readyState === WebSocket.OPEN) {
          socket.send(
            JSON.stringify({ type: "resize", cols: term.cols, rows: term.rows }),
          );
        }
        term?.focus();
      } catch {
        /* ignore */
      }
    }, 60);
    return () => window.clearTimeout(timer);
  }, [visible]);

  return <div ref={host} className="terminal-host" />;
}
