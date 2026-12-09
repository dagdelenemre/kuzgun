// Çalıştırma: node src/lib/codec.test.ts   (Node 22.18+ TypeScript'i doğrudan çalıştırır)
import assert from "node:assert/strict";
import { b64decode, b64encode, jwtDecode, md5, runRecipe, suggest } from "./codec.ts";

assert.equal(md5(""), "d41d8cd98f00b204e9800998ecf8427e");
assert.equal(md5("The quick brown fox jumps over the lazy dog"), "9e107d9d372bb6826bd81d3542a419d6");
assert.equal(md5("ğüşıöç"), md5("ğüşıöç"));
assert.equal(md5("a".repeat(1000)).length, 32);

assert.equal(b64encode("Kuzgun ğüş"), "S3V6Z3VuIMSfw7zFnw==");
assert.equal(b64decode("S3V6Z3VuIMSfw7zFnw"), "Kuzgun ğüş");

const jwt = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxIiwiZXhwIjoxfQ.";
const out = jwtDecode(jwt);
assert.ok(out.includes('"alg": "none"'));
assert.ok(out.includes("süresi dolmuş"));

assert.equal(suggest(jwt), "jwt");
assert.equal(suggest("a%20b"), "urldec");
assert.equal(suggest("SGVsbG8gZGVuZW1l"), "b64dec");

const r = await runRecipe("<script>", ["htmlenc", "b64enc", "b64dec", "htmldec"]);
assert.equal(r.output, "<script>");
assert.equal(r.error, undefined);

const sha = await runRecipe("abc", ["sha256"]);
assert.equal(sha.output, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");

const bad = await runRecipe("zz", ["hexdec"]);
assert.ok(bad.error?.startsWith("1. adım"));

console.log("codec: tüm testler geçti");
