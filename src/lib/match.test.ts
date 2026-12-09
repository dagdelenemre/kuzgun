// Çalıştırma: node src/lib/match.test.ts
import assert from "node:assert/strict";
import { matchesAny, patternToRegExp } from "./match.ts";

const t = (p: string, u: string) => patternToRegExp(p).test(u);
assert.ok(t("*://*.example.com/*", "https://example.com/"));
assert.ok(t("*://*.example.com/*", "https://www.example.com/a?b=1"));
assert.ok(!t("*://*.example.com/*", "https://evil-example.com/"));
assert.ok(!t("*://*.example.com/*", "https://example.com.evil.org/"));
assert.ok(t("https://site.org/*", "https://site.org/x/y"));
assert.ok(!t("https://site.org/*", "http://site.org/x"));
assert.ok(t("*://*/*", "http://localhost:3000/"));
assert.ok(t("*://localhost/*", "http://localhost:5173/app"));
assert.ok(t("<all_urls>", "file:///C:/x.html"));
assert.ok(t("https://*.github.com/*/issues", "https://api.github.com/a/b/issues"));
assert.ok(t("*example*", "https://my-example.net/"));
assert.ok(matchesAny("https://a.b/", ["bozuk[", "*://a.b/*"]));
console.log("match: tüm testler geçti");
