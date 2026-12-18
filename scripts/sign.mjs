// Signs a release for the in-app updater, in minisign's format (what `minisign-verify` in lucent-app checks).
//   node scripts/sign.mjs keygen          makes the key, once (never over an existing one), and prints the public half
//   node scripts/sign.mjs sign <file>     writes <file>.sig
// The private key lives outside the repository: %USERPROFILE%\.hatems-lucent\signing-key.pem, or LUCENT_SIGNING_KEY.
// Whoever holds it can publish updates that every copy accepts; losing it means no copy can be updated any more.
import { createHash, createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { basename, dirname, join } from "node:path";

const keyPath = process.env.LUCENT_SIGNING_KEY || join(homedir(), ".hatems-lucent", "signing-key.pem");
const b64 = (b) => Buffer.from(b).toString("base64");

function parts(priv) {
  const raw = createPublicKey(priv).export({ type: "spki", format: "der" }).subarray(-32);
  // The key's id follows from the key itself: nothing else to keep.
  return { raw, id: createHash("sha256").update(raw).digest().subarray(0, 8) };
}

function publicKey(priv) {
  const { raw, id } = parts(priv);
  const name = Buffer.from(id).reverse().toString("hex").toUpperCase();
  return b64(`untrusted comment: minisign public key: ${name}\n${b64(Buffer.concat([Buffer.from("Ed"), id, raw]))}\n`);
}

const [cmd, file] = process.argv.slice(2);
if (cmd === "keygen") {
  if (existsSync(keyPath)) throw new Error(`${keyPath} exists already: it is kept`);
  mkdirSync(dirname(keyPath), { recursive: true });
  const { privateKey } = generateKeyPairSync("ed25519");
  writeFileSync(keyPath, privateKey.export({ type: "pkcs8", format: "pem" }), { flag: "wx", mode: 0o600 });
  console.log(publicKey(privateKey));
} else if (cmd === "public") {
  console.log(publicKey(createPrivateKey(readFileSync(keyPath))));
} else if (cmd === "sign" && file) {
  const priv = createPrivateKey(readFileSync(keyPath));
  const { id } = parts(priv);
  // "ED": the file's BLAKE2b-512 is signed, not the file.
  const sig = sign(null, createHash("blake2b512").update(readFileSync(file)).digest(), priv);
  const trusted = `timestamp:${Math.floor(Date.now() / 1000)}\tfile:${basename(file)}`;
  const all = sign(null, Buffer.concat([sig, Buffer.from(trusted)]), priv);
  writeFileSync(`${file}.sig`, b64(`untrusted comment: signature from Hatem's Lucent\n${b64(Buffer.concat([Buffer.from("ED"), id, sig]))}\ntrusted comment: ${trusted}\n${b64(all)}\n`));
  console.log(`${file}.sig`);
} else {
  console.error("usage: node scripts/sign.mjs keygen | public | sign <file>");
  process.exit(2);
}
