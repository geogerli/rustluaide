type DebugEventHandler = (message: Record<string, unknown>) => void;

interface Pending {
  resolve: (value: Record<string, unknown>) => void;
  reject: (error: Error) => void;
  timer: number;
}

class DebugSocket {
  private socket: WebSocket | null = null;
  private pending = new Map<number, Pending>();
  private seq = 100;
  private handler: DebugEventHandler | null = null;
  private queue: string[] = [];
  private retry: number | null = null;
  private connected = false;

  connect(handler: DebugEventHandler) {
    this.handler = handler;
    this.open();
  }

  private open() {
    if (this.socket && this.socket.readyState <= WebSocket.OPEN) {
      return;
    }
    const protocol = window.location.protocol === "https:" ? "wss" : "ws";
    const socket = new WebSocket(`${protocol}://${window.location.host}/ws/debug`);
    this.socket = socket;

    socket.onopen = () => {
      this.connected = true;
      const queue = this.queue;
      this.queue = [];
      for (const message of queue) {
        socket.send(message);
      }
    };

    socket.onmessage = (event) => {
      let message: Record<string, unknown>;
      try {
        message = JSON.parse(String(event.data));
      } catch {
        return;
      }
      const id = typeof message.id === "number" ? message.id : null;
      if (id !== null && this.pending.has(id)) {
        const entry = this.pending.get(id)!;
        window.clearTimeout(entry.timer);
        this.pending.delete(id);
        entry.resolve(message);
        return;
      }
      this.handler?.(message);
    };

    socket.onclose = () => {
      this.connected = false;
      this.socket = null;
      for (const [id, entry] of this.pending) {
        window.clearTimeout(entry.timer);
        entry.reject(new Error("debug socket closed"));
        this.pending.delete(id);
      }
      if (this.retry === null) {
        this.retry = window.setTimeout(() => {
          this.retry = null;
          this.open();
        }, 1500);
      }
    };

    socket.onerror = () => {
      socket.close();
    };
  }

  request(
    cmd: string,
    params: Record<string, unknown> = {},
    timeoutMs = 15000,
  ): Promise<Record<string, unknown>> {
    const id = this.seq++;
    const payload = JSON.stringify({ id, cmd, ...params });
    return new Promise((resolve, reject) => {
      const timer = window.setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`debug command timed out: ${cmd}`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      if (this.connected && this.socket?.readyState === WebSocket.OPEN) {
        this.socket.send(payload);
      } else {
        this.queue.push(payload);
        this.open();
      }
    });
  }

  notify(cmd: string, params: Record<string, unknown> = {}) {
    const id = this.seq++;
    const payload = JSON.stringify({ id, cmd, ...params });
    if (this.connected && this.socket?.readyState === WebSocket.OPEN) {
      this.socket.send(payload);
    } else {
      this.queue.push(payload);
      this.open();
    }
  }
}

export const debugSocket = new DebugSocket();
