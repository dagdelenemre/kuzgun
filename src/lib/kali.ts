// Kali araç menüsü. {url} {host} {domain} hedeften doldurulur ve kabuk için tırnaklanır.
import { shq } from "./term.svelte";

export interface Tool {
  name: string;
  cmd: string;
  /** Arayüzlü (WSLg ile ayrı pencerede açılır). */
  gui?: boolean;
}

export interface ToolGroup {
  id: string;
  tools: Tool[];
}

export const TOOL_GROUPS: ToolGroup[] = [
  {
    id: "recon",
    tools: [
      { name: "nmap", cmd: "nmap -sV -T4 {host}" },
      { name: "whois", cmd: "whois {domain}" },
      { name: "dig", cmd: "dig +noall +answer {domain} ANY" },
      { name: "whatweb", cmd: "whatweb {url}" },
      { name: "subfinder", cmd: "subfinder -d {domain}" },
      { name: "amass", cmd: "amass enum -passive -d {domain}" },
      { name: "sslscan", cmd: "sslscan {host}" },
      { name: "theHarvester", cmd: "theHarvester -d {domain} -b all" },
    ],
  },
  {
    id: "web",
    tools: [
      { name: "nikto", cmd: "nikto -h {url}" },
      { name: "gobuster", cmd: "gobuster dir -u {url} -w /usr/share/wordlists/dirb/common.txt" },
      { name: "ffuf", cmd: "ffuf -u {url}/FUZZ -w /usr/share/wordlists/dirb/common.txt" },
      { name: "sqlmap", cmd: "sqlmap -u {url} --batch" },
      { name: "wpscan", cmd: "wpscan --url {url}" },
      { name: "nuclei", cmd: "nuclei -u {url}" },
      { name: "wafw00f", cmd: "wafw00f {url}" },
    ],
  },
  {
    id: "pass",
    tools: [
      { name: "hashid", cmd: "hashid " },
      { name: "john", cmd: "john --wordlist=/usr/share/wordlists/rockyou.txt " },
      { name: "hashcat", cmd: "hashcat -m 0 -a 0 hash.txt /usr/share/wordlists/rockyou.txt" },
      { name: "hydra", cmd: "hydra -l admin -P /usr/share/wordlists/rockyou.txt {host} ssh" },
      { name: "rockyou", cmd: "sudo gunzip -k /usr/share/wordlists/rockyou.txt.gz" },
    ],
  },
  {
    id: "exploit",
    tools: [
      { name: "searchsploit", cmd: "searchsploit " },
      { name: "msfconsole", cmd: "msfconsole -q" },
      { name: "nc listener", cmd: "nc -lvnp 4444" },
      { name: "python http", cmd: "python3 -m http.server 8000" },
    ],
  },
  {
    id: "gui",
    tools: [
      { name: "Burp Suite", cmd: "burpsuite >/dev/null 2>&1 &", gui: true },
      { name: "ZAP", cmd: "zaproxy >/dev/null 2>&1 &", gui: true },
      { name: "Wireshark", cmd: "wireshark >/dev/null 2>&1 &", gui: true },
      { name: "Kali masaüstü", cmd: "kex --win -s", gui: true },
    ],
  },
];

/** Kurulum paketleri (Kali metapaketleri). */
export const PACKAGES: { name: string; pkg: string }[] = [
  { name: "default", pkg: "kali-linux-default" },
  { name: "web", pkg: "kali-tools-web" },
  { name: "recon", pkg: "kali-tools-information-gathering" },
  { name: "pass", pkg: "kali-tools-passwords" },
  { name: "exploit", pkg: "kali-tools-exploitation" },
  { name: "desktop", pkg: "kali-win-kex" },
];

export function packageCmd(pkg: string): string {
  return `sudo apt update && sudo apt install -y ${pkg}`;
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
    const host = u.hostname.replace(/^\[|\]$/g, "");
    const url = `${u.protocol}//${u.host}${u.pathname === "/" ? "" : u.pathname}${u.search}`;
    return { url, host, domain: host.replace(/^www\./, "") };
  } catch {
    return { url: s, host: s, domain: s };
  }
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
