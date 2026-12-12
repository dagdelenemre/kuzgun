// Kali araç menüsü. {url} {host} {domain} hedeften doldurulur ve kabuk için tırnaklanır.
import { shq } from "./term.svelte";
import { isLinux } from "./platform";

export interface Tool {
  name: string;
  cmd: string;
  /** Kuzgun ağından geçen terminalde kullanılacak komut. Yoksa: proxychains4 -q + cmd. */
  routed?: string;
  /** Ağa çıkmaz ya da kendi proxy ayarını okur (HTTP_PROXY): olduğu gibi çalışır. */
  plain?: boolean;
  /** Arayüzlü (WSLg ile ayrı pencerede açılır). */
  gui?: boolean;
}

export interface ToolGroup {
  id: string;
  tools: Tool[];
}

const WL = "/usr/share/wordlists/dirb/common.txt";
const ROCKYOU = "/usr/share/wordlists/rockyou.txt";

export const TOOL_GROUPS: ToolGroup[] = [
  {
    id: "recon",
    tools: [
      // SYN tarama ham paket ister, proxy'den geçemez: Kuzgun ağında bağlantı (-sT) taraması.
      { name: "nmap", cmd: "nmap -sV -T4 {host}", routed: "proxychains4 -q nmap -sT -Pn -sV {host}" },
      { name: "whois", cmd: "whois {domain}" },
      { name: "dig", cmd: "dig +noall +answer {domain} ANY", routed: "proxychains4 -q dig +tcp +noall +answer {domain} ANY @1.1.1.1" },
      { name: "whatweb", cmd: "whatweb {url}" },
      { name: "subfinder", cmd: "subfinder -d {domain}", plain: true },
      { name: "amass", cmd: "amass enum -passive -d {domain}", plain: true },
      { name: "sslscan", cmd: "sslscan {host}" },
      { name: "theHarvester", cmd: "theHarvester -d {domain} -b all" },
      { name: "curl -I", cmd: "curl -sSIL {url}", plain: true },
    ],
  },
  {
    id: "web",
    tools: [
      { name: "nikto", cmd: "nikto -h {url}" },
      { name: "gobuster", cmd: `gobuster dir -u {url} -w ${WL}`, plain: true },
      { name: "ffuf", cmd: `ffuf -u {url}/FUZZ -w ${WL}`, plain: true },
      { name: "sqlmap", cmd: "sqlmap -u {url} --batch" },
      { name: "wpscan", cmd: "wpscan --url {url}" },
      { name: "nuclei", cmd: "nuclei -u {url}", plain: true },
      { name: "wafw00f", cmd: "wafw00f {url}" },
    ],
  },
  {
    id: "pass",
    tools: [
      { name: "hashid", cmd: "hashid ", plain: true },
      { name: "john", cmd: `john --wordlist=${ROCKYOU} hash.txt`, plain: true },
      { name: "hashcat", cmd: `hashcat -m 0 -a 0 hash.txt ${ROCKYOU}`, plain: true },
      { name: "hydra", cmd: `hydra -l admin -P ${ROCKYOU} {host} ssh` },
      { name: "rockyou", cmd: "sudo gunzip -k /usr/share/wordlists/rockyou.txt.gz", plain: true },
    ],
  },
  {
    id: "exploit",
    tools: [
      { name: "searchsploit", cmd: "searchsploit ", plain: true },
      { name: "msfconsole", cmd: "msfconsole -q", plain: true },
      { name: "nc listener", cmd: "nc -lvnp 4444", plain: true },
      { name: "python http", cmd: "python3 -m http.server 8000", plain: true },
    ],
  },
  {
    id: "gui",
    tools: [
      { name: "Burp Suite", cmd: "burpsuite >/dev/null 2>&1 &", gui: true, plain: true },
      { name: "ZAP", cmd: "zaproxy >/dev/null 2>&1 &", gui: true, plain: true },
      { name: "Wireshark", cmd: "wireshark >/dev/null 2>&1 &", gui: true, plain: true },
      // Win-KeX yalnızca WSL'de anlamlı.
      ...(isLinux ? [] : [{ name: "Kali masaüstü", cmd: "kex --win -s", gui: true, plain: true }]),
    ],
  },
];

/** Kurulum paketleri (Kali metapaketleri). apt, HTTP_PROXY'yi okuduğu için Kuzgun ağında da çalışır. */
/** Linux'ta araç seti, dağıtımın paket yöneticisini tanıyan betikle kurulur (kali-* paketleri yalnızca Kali'de var). */
export const LINUX_TOOLS_PKG = "kuzgun-tools";

export const PACKAGES: { name: string; pkg: string }[] = isLinux
  ? [{ name: "kuzgun", pkg: LINUX_TOOLS_PKG }]
  : [
      { name: "default", pkg: "kali-linux-default" },
      { name: "web", pkg: "kali-tools-web" },
      { name: "recon", pkg: "kali-tools-information-gathering" },
      { name: "pass", pkg: "kali-tools-passwords" },
      { name: "exploit", pkg: "kali-tools-exploitation" },
      { name: "proxychains", pkg: "proxychains4" },
      { name: "desktop", pkg: "kali-win-kex" },
    ];

/** Paketi kuran komut. Linux araç seti için `script` kurulum betiğinin yoludur (tools_status). */
export function packageCmd(pkg: string, script?: string | null): string {
  if (pkg === LINUX_TOOLS_PKG) return script ? `sh ${shq(script)}` : "sh install-tools.sh";
  return `sudo -E apt update && sudo -E apt install -y ${pkg}`;
}

export interface Target {
  url: string;
  host: string;
  domain: string;
}

export function parseTarget(raw: string): Target {
  const s = raw.trim();
  if (!s) return { url: "", host: "", domain: "" };
  try {
    const u = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(s) ? s : `http://${s}`);
    if (u.protocol !== "http:" && u.protocol !== "https:") return { url: "", host: "", domain: "" };
    const host = u.hostname.replace(/^\[|\]$/g, "");
    const url = `${u.protocol}//${u.host}${u.pathname === "/" ? "" : u.pathname}${u.search}`;
    return { url, host, domain: host.replace(/^www\./, "") };
  } catch {
    return { url: s, host: s, domain: s };
  }
}

/** Aracın bu terminal için komutu (Kuzgun ağında proxychains ile sarılır). */
export function commandFor(tool: Tool, routed: boolean): string {
  if (!routed || tool.plain) return tool.cmd;
  return tool.routed ?? `proxychains4 -q ${tool.cmd}`;
}

/** Şablonu doldurur. Hedef gerekip boşsa null. */
export function fill(cmd: string, t: Target): string | null {
  let missing = false;
  const out = cmd.replace(/\{(url|host|domain)\}/g, (_, k: keyof Target) => {
    if (!t[k]) missing = true;
    return shq(t[k]);
  });
  return missing ? null : out;
}
