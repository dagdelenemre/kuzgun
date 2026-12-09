// Araç paneli durumu: hangi panel açık, ağ kaydı (CDP olaylarından), sertifika durumu, tekrarla taslağı.
import { ipc, events } from "./ipc";
import { app } from "./store.svelte";
import type { RepeatRequest } from "./types";

export type Panel = "network" | "repeater" | "storage" | "cert" | "decoder" | "rules" | "scripts" | `plugin:${string}`;

export interface NetEntry {
  key: string;
  requestId: string;
  method: string;
  url: string;
  type: string;
  status?: number;
  statusText?: string;
  mimeType?: string;
  reqHeaders: Record<string, string>;
  resHeaders?: Record<string, string>;
  postData?: string;
  size?: number;
  start: number;
  end?: number;
  failed?: string;
  remoteIp?: string;
  protocol?: string;
  fromCache?: boolean;
  security?: SecurityDetails;
}

export interface SecurityDetails {
  protocol?: string;
  keyExchange?: string;
  keyExchangeGroup?: string;
  cipher?: string;
  subjectName?: string;
  sanList?: string[];
  issuer?: string;
  validFrom?: number;
  validTo?: number;
}

export interface CertState {
  securityState?: string;
  protocol?: string;
  keyExchange?: string;
  keyExchangeGroup?: string;
  cipher?: string;
  subjectName?: string;
  issuer?: string;
  validFrom?: number;
  validTo?: number;
  certificate?: string[];
  certificateNetworkError?: string | null;
}

const MAX_ENTRIES = 1500;
const NET_EVENTS = [
  "Network.requestWillBeSent",
  "Network.requestWillBeSentExtraInfo",
  "Network.responseReceived",
  "Network.responseReceivedExtraInfo",
  "Network.loadingFinished",
  "Network.loadingFailed",
  "Security.visibleSecurityStateChanged",
];
const ENABLES = ["Network.enable", "Security.enable"];

class ToolsState {
  open = $state(false);
  panel = $state<Panel>("network");
  width = $state(Number(localStorage.getItem("kuzgun.tools.width")) || 480);
  net = $state<Record<number, NetEntry[]>>({});
  paused = $state(false);
  cert = $state<Record<number, CertState>>({});
  decoderInput = $state("");
  decoderSeq = $state(0);
  repeater = $state<RepeatRequest>({ method: "GET", url: "", headers: [], body: "", insecure: false });
  repeaterSeq = $state(0);
  private subscribed: number | null = null;
  // requestId → son kayıt anahtarı (yönlendirmelerde yeni satır açılır)
  private keyOf = new Map<string, string>();

  setWidth(w: number) {
    this.width = Math.round(Math.min(Math.max(w, 320), Math.max(360, window.innerWidth - 420)));
    localStorage.setItem("kuzgun.tools.width", String(this.width));
  }

  show(panel?: Panel) {
    if (panel) this.panel = panel;
    this.open = true;
  }

  toggle(panel?: Panel) {
    if (this.open && (!panel || panel === this.panel)) this.open = false;
    else this.show(panel);
  }

  /** Panel açıkken aktif sekmenin CDP olaylarına abone ol; kapanınca bırak. */
  async syncSubscription() {
    const want = this.open ? (app.activeTab?.id ?? null) : null;
    if (want === this.subscribed) return;
    if (this.subscribed != null) await ipc.cdpUnsubscribe(this.subscribed).catch(() => {});
    this.subscribed = want;
    if (want != null) await ipc.cdpSubscribe(want, NET_EVENTS, ENABLES).catch(() => {});
  }

  clear(tab: number) {
    this.net[tab] = [];
  }

  private entries(tab: number): NetEntry[] {
    // Not: `??=` ham diziyi döndürür; reaktif vekili almak için atamadan sonra yeniden oku.
    if (!this.net[tab]) this.net[tab] = [];
    return this.net[tab];
  }

  private find(tab: number, requestId: string): NetEntry | undefined {
    const key = this.keyOf.get(`${tab}:${requestId}`);
    if (!key) return;
    const list = this.net[tab];
    for (let i = list.length - 1; i >= 0; i--) if (list[i].key === key) return list[i];
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  handle(tab: number, event: string, p: any) {
    if (event === "Security.visibleSecurityStateChanged") {
      const v = p.visibleSecurityState ?? {};
      this.cert[tab] = { securityState: v.securityState, ...(v.certificateSecurityState ?? {}) };
      return;
    }
    if (this.paused) return;
    switch (event) {
      case "Network.requestWillBeSent": {
        if (p.redirectResponse) {
          const prev = this.find(tab, p.requestId);
          if (prev) {
            prev.status = p.redirectResponse.status;
            prev.statusText = p.redirectResponse.statusText;
            prev.resHeaders = p.redirectResponse.headers;
            prev.end = p.timestamp;
          }
        }
        const key = `${p.requestId}#${Math.random().toString(36).slice(2, 7)}`;
        this.keyOf.set(`${tab}:${p.requestId}`, key);
        const list = this.entries(tab);
        list.push({
          key,
          requestId: p.requestId,
          method: p.request.method,
          url: p.request.url + (p.request.urlFragment ?? ""),
          type: p.type ?? "Other",
          reqHeaders: p.request.headers ?? {},
          postData: p.request.postData,
          start: p.timestamp,
        });
        if (list.length > MAX_ENTRIES) list.splice(0, list.length - MAX_ENTRIES);
        break;
      }
      case "Network.requestWillBeSentExtraInfo": {
        // Çerezler dahil, gerçekten gönderilen ham başlıklar.
        const e = this.find(tab, p.requestId);
        if (e) e.reqHeaders = { ...e.reqHeaders, ...p.headers };
        break;
      }
      case "Network.responseReceived": {
        const e = this.find(tab, p.requestId);
        if (!e) break;
        const r = p.response;
        e.status = r.status;
        e.statusText = r.statusText;
        e.mimeType = r.mimeType;
        e.resHeaders = { ...(e.resHeaders ?? {}), ...r.headers };
        e.remoteIp = r.remoteIPAddress ? `${r.remoteIPAddress}:${r.remotePort}` : undefined;
        e.protocol = r.protocol;
        e.fromCache = r.fromDiskCache || r.fromServiceWorker;
        e.security = r.securityDetails;
        e.type = p.type ?? e.type;
        break;
      }
      case "Network.responseReceivedExtraInfo": {
        // Set-Cookie dahil ham yanıt başlıkları.
        const e = this.find(tab, p.requestId);
        if (e) e.resHeaders = { ...(e.resHeaders ?? {}), ...p.headers };
        break;
      }
      case "Network.loadingFinished": {
        const e = this.find(tab, p.requestId);
        if (e) {
          e.size = p.encodedDataLength;
          e.end = p.timestamp;
        }
        break;
      }
      case "Network.loadingFailed": {
        const e = this.find(tab, p.requestId);
        if (e) {
          e.failed = p.blockedReason ? `engellendi: ${p.blockedReason}` : p.canceled ? "iptal" : p.errorText;
          e.end = p.timestamp;
        }
        break;
      }
    }
  }

  async init() {
    return Promise.all([
      events.on<{ tab: number; event: string; params: string }>("cdp-event", ({ tab, event, params }) => {
        try {
          this.handle(tab, event, JSON.parse(params));
        } catch {
          /* bozuk olay */
        }
      }),
      events.on<{ panel: Panel; input: string }>("tools-open", ({ panel, input }) => {
        if (panel === "decoder") this.sendToDecoder(input);
        else this.show(panel);
      }),
    ]);
  }

  sendToDecoder(text: string) {
    this.decoderInput = text;
    this.decoderSeq++;
    this.show("decoder");
  }

  sendToRepeater(e: NetEntry) {
    const skip = /^(:|content-length$|host$|connection$|accept-encoding$)/i;
    this.repeater = {
      method: e.method,
      url: e.url,
      headers: Object.entries(e.reqHeaders).filter(([k]) => !skip.test(k)),
      body: e.postData ?? "",
      insecure: this.repeater.insecure,
    };
    this.repeaterSeq++;
    this.show("repeater");
  }
}

export const tools = new ToolsState();

/** İsteği cURL komutu olarak verir (POSIX kabuk tırnaklamasıyla). */
export function toCurl(e: Pick<NetEntry, "method" | "url" | "reqHeaders" | "postData">): string {
  const q = (s: string) => `'${s.replace(/'/g, `'\\''`)}'`;
  const parts = ["curl", q(e.url)];
  if (e.method !== "GET") parts.push("-X", e.method);
  for (const [k, v] of Object.entries(e.reqHeaders)) {
    if (k.startsWith(":")) continue;
    parts.push("-H", q(`${k}: ${v}`));
  }
  if (e.postData) parts.push("--data-raw", q(e.postData));
  return parts.join(" ");
}

export const JWT_RE = /^eyJ[\w-]+\.[\w-]+\.?[\w-]*$/;
