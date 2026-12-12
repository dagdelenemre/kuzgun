#!/bin/sh
# Kuzgun araç seti: terminal panelindeki araçları dağıtımın kendi paket yöneticisiyle kurar.
# Dağıtımda bulunmayan paketler atlanır; kurulu olanlara dokunulmaz. Yönetici parolası sudo ile sorulur.
set -u

# Araç → paket adları. Sıra: apt (Debian, Ubuntu, Kali, Mint), dnf (Fedora), pacman (Arch), zypper (openSUSE).
APT="nmap whois dnsutils whatweb sslscan curl nikto gobuster ffuf sqlmap wafw00f hashid john hashcat hydra netcat-openbsd proxychains4 exploitdb subfinder amass nuclei wpscan theharvester dirb wordlists python3"
DNF="nmap whois bind-utils sslscan curl nikto john hashcat hydra nmap-ncat proxychains-ng sqlmap ffuf gobuster python3"
PACMAN="nmap whois bind sslscan curl nikto gobuster ffuf sqlmap john hashcat hydra openbsd-netcat proxychains-ng python"
ZYPPER="nmap whois bind-utils sslscan curl john hashcat hydra netcat-openbsd proxychains-ng python3"

say() { printf '\033[38;5;141m[kuzgun]\033[0m %s\n' "$*"; }

if command -v apt-get >/dev/null 2>&1; then
  say "apt ile kuruluyor (Debian / Ubuntu / Kali)…"
  sudo apt-get update || exit 1
  # Depoda olmayan bir ad tüm kurulumu durdurur: yalnızca bulunanları kur.
  pkgs=""
  for p in $APT; do
    if apt-cache show "$p" >/dev/null 2>&1; then pkgs="$pkgs $p"; else say "depoda yok, atlandı: $p"; fi
  done
  # shellcheck disable=SC2086
  sudo apt-get install -y $pkgs
elif command -v dnf >/dev/null 2>&1; then
  say "dnf ile kuruluyor (Fedora)…"
  # dnf5: --skip-unavailable; dnf4: strict=0.
  # shellcheck disable=SC2086
  sudo dnf install -y --skip-unavailable $DNF 2>/dev/null || sudo dnf install -y --setopt=strict=0 $DNF
elif command -v pacman >/dev/null 2>&1; then
  say "pacman ile kuruluyor (Arch)…"
  pkgs=""
  for p in $PACMAN; do
    if pacman -Si "$p" >/dev/null 2>&1; then pkgs="$pkgs $p"; else say "depoda yok, atlandı: $p"; fi
  done
  # shellcheck disable=SC2086
  sudo pacman -S --needed --noconfirm $pkgs
elif command -v zypper >/dev/null 2>&1; then
  say "zypper ile kuruluyor (openSUSE)…"
  for p in $ZYPPER; do sudo zypper --non-interactive install "$p" || say "kurulamadı, atlandı: $p"; done
else
  say "Paket yöneticisi tanınmadı (apt, dnf, pacman, zypper). Araçları dağıtımının yöntemiyle kur."
  exit 1
fi
say "Bitti. Kurulamayanlar dağıtımın depolarında yok; Kali'de hepsi bulunur."
