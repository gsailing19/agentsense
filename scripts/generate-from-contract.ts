#!/usr/bin/env npx tsx
/**
 * generate-from-contract.ts — Code generator for AgentSense Tauri contract.
 *
 * Reads contracts/tauri-commands.yaml and produces:
 *   - app/src/lib/contract.generated.ts   (TS types + type-safe wrappers)
 *   - app/src-tauri/src/contract.generated.rs  (Rust structs with serde)
 *
 * Usage:
 *   npx tsx scripts/generate-from-contract.ts           # write generated files
 *   npx tsx scripts/generate-from-contract.ts --check   # dry-run, diff against current
 */

import * as fs from "fs";
import * as path from "path";
import { fileURLToPath } from "url";
import { load } from "js-yaml";

// ── Paths ────────────────────────────────────────────────────────

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT = path.resolve(__dirname, "..");

const CONTRACT_PATH = path.join(ROOT, "contracts/tauri-commands.yaml");
const TS_OUT = path.join(ROOT, "app/src/lib/contract.generated.ts");
const RS_OUT = path.join(ROOT, "app/src-tauri/src/contract_generated.rs");

// ── Type definitions for the YAML structure ─────────────────────

interface ContractField {
  name: string;
  type: string;
  values?: string[];  // restrict string to union literal type
}

interface ContractType {
  fields: ContractField[];
}

interface CommandParam {
  name: string;
  type: string;
}

interface ContractCommand {
  params: CommandParam[];
  returns: string;
}

interface ContractEvent {
  type: string;
}

interface Contract {
  types: Record<string, ContractType>;
  commands: Record<string, ContractCommand>;
  events: Record<string, ContractEvent>;
}

// ── Type mapping ─────────────────────────────────────────────────

interface TypeInfo {
  ts: string;
  rust: string;
}

const PRIMITIVES: Record<string, TypeInfo> = {
  string: { ts: "string", rust: "String" },
  number: { ts: "number", rust: "i64" },
  boolean: { ts: "boolean", rust: "bool" },
  void: { ts: "void", rust: "()" },
  json: { ts: "unknown", rust: "serde_json::Value" },
};

function resolveType(raw: string, forRust: boolean, fieldContext = false): string {
  let t = raw;
  let optional = false;
  let array = false;

  if (t.endsWith("?")) {
    optional = true;
    t = t.slice(0, -1);
  }
  if (t.endsWith("[]")) {
    array = true;
    t = t.slice(0, -2);
  }

  const prim = PRIMITIVES[t];
  let base: string;
  if (prim) {
    base = forRust ? prim.rust : prim.ts;
  } else {
    base = t; // user-defined type reference
  }

  if (array) {
    base = forRust ? `Vec<${base}>` : `${base}[]`;
  }
  if (optional) {
    if (forRust) {
      base = `Option<${base}>`;
    } else if (!fieldContext) {
      // In return types / standalone: null represents Rust None
      base = `${base} | null`;
    }
    // In field context: ? on the field name already expresses optionality
  }
  return base;
}

/** snake_case → camelCase */
function toCamel(s: string): string {
  return s.replace(/_([a-z])/g, (_, c) => c.toUpperCase());
}

/** camelCase/snake_case → snake_case */
function toSnake(s: string): string {
  return s.replace(/([A-Z])/g, "_$1").toLowerCase();
}

// ── Generators ───────────────────────────────────────────────────

function generateTS(contract: Contract): string {
  const L = "\n";

  let out = "";
  out += "// Auto-generated from contracts/tauri-commands.yaml" + L;
  out += "// DO NOT EDIT MANUALLY. Run: npx tsx scripts/generate-from-contract.ts" + L;
  out += L;
  out += 'import { invoke } from "@tauri-apps/api/core";' + L;
  out += L;
  out += "// ── Shared Types ──" + L;
  out += L;

  for (const [name, t] of Object.entries(contract.types)) {
    out += `export interface ${name} {` + L;
    for (const f of t.fields) {
      let tsType: string;
      if (f.values && f.values.length > 0) {
        tsType = f.values.map(v => `"${v}"`).join(" | ");
      } else {
        tsType = resolveType(f.type, false, true);
      }
      const opt = f.type.endsWith("?");
      out += `  ${f.name}${opt ? "?" : ""}: ${tsType};` + L;
    }
    out += "}" + L;
    out += L;
  }

  out += "// ── Type-safe Command Wrappers ──" + L;
  out += L;

  for (const [name, cmd] of Object.entries(contract.commands)) {
    const paramEntries: string[] = [];
    const argEntries: string[] = [];
    for (const p of cmd.params) {
      const tsType = resolveType(p.type, false, true);
      const camel = toCamel(p.name);
      const opt = p.type.endsWith("?");
      paramEntries.push(`${camel}${opt ? "?" : ""}: ${tsType}`);
      argEntries.push(camel);
    }

    let retTs: string;
    const ret = cmd.returns;
    if (ret === "void") retTs = "void";
    else if (ret === "json") retTs = "unknown";
    else retTs = resolveType(ret, false);

    const paramStr = paramEntries.join(", ");
    const argStr = argEntries.length === 0
      ? ""
      : `, { ${argEntries.join(", ")} }`;

    out += `export async function ${name}(${paramStr}): Promise<${retTs}> {` + L;
    out += `  return invoke("${name}"${argStr});` + L;
    out += "}" + L;
    out += L;
  }

  out += "// ── Event Payload Map ──" + L;
  out += L;
  out += "export interface ContractEventPayload {" + L;
  for (const [evName, ev] of Object.entries(contract.events)) {
    let tsType: string;
    if (ev.type === "void") tsType = "void";
    else if (ev.type === "string") tsType = "string";
    else if (ev.type === "json") tsType = "unknown";
    else tsType = ev.type;
    out += `  "${evName}": ${tsType};` + L;
  }
  out += "}" + L;

  return out;
}

function generateRust(contract: Contract): string {
  const L = "\n";

  let out = "";
  out += "// Auto-generated from contracts/tauri-commands.yaml" + L;
  out += "// DO NOT EDIT MANUALLY. Run: npx tsx scripts/generate-from-contract.ts" + L;
  out += L;
  out += "use serde::{Deserialize, Serialize};" + L;
  out += L;

  for (const [name, t] of Object.entries(contract.types)) {
    out += `#[derive(Debug, Clone, Serialize, Deserialize)]` + L;
    out += `pub struct ${name} {` + L;
    for (const f of t.fields) {
      const rustType = resolveType(f.type, true);
      const snake = toSnake(f.name);
      if (f.type.endsWith("?")) {
        out += `    #[serde(default, skip_serializing_if = "Option::is_none")]` + L;
      }
      if (f.values && f.values.length > 0) {
        out += `    /// Valid values: ${f.values.join(" | ")}` + L;
      }
      out += `    pub ${snake}: ${rustType},` + L;
    }
    out += "}" + L;
    out += L;
  }

  return out;
}

// ── Main ─────────────────────────────────────────────────────────

function main() {
  const checkMode = process.argv.includes("--check");

  const raw = fs.readFileSync(CONTRACT_PATH, "utf8");
  const contract = load(raw) as Contract;

  if (!contract.types || !contract.commands || !contract.events) {
    console.error("Invalid contract YAML: missing types, commands, or events section");
    process.exit(1);
  }

  const tsOut = generateTS(contract);
  const rsOut = generateRust(contract);

  if (checkMode) {
    let ok = true;

    // Check TS
    if (fs.existsSync(TS_OUT)) {
      const currentTs = fs.readFileSync(TS_OUT, "utf8");
      if (currentTs !== tsOut) {
        console.error("[FAIL] contract.generated.ts out of sync with tauri-commands.yaml");
        console.error("  Run: npx tsx scripts/generate-from-contract.ts");
        ok = false;
      } else {
        console.log("[OK] contract.generated.ts matches contract");
      }
    } else {
      console.error("[FAIL] contract.generated.ts missing");
      ok = false;
    }

    // Check Rust
    if (fs.existsSync(RS_OUT)) {
      const currentRs = fs.readFileSync(RS_OUT, "utf8");
      if (currentRs !== rsOut) {
        console.error("[FAIL] contract.generated.rs out of sync with tauri-commands.yaml");
        console.error("  Run: npx tsx scripts/generate-from-contract.ts");
        ok = false;
      } else {
        console.log("[OK] contract.generated.rs matches contract");
      }
    } else {
      console.error("[FAIL] contract.generated.rs missing");
      ok = false;
    }

    if (!ok) process.exit(1);
  } else {
    fs.mkdirSync(path.dirname(TS_OUT), { recursive: true });
    fs.mkdirSync(path.dirname(RS_OUT), { recursive: true });
    fs.writeFileSync(TS_OUT, tsOut);
    console.log(`Wrote ${TS_OUT}`);
    fs.writeFileSync(RS_OUT, rsOut);
    console.log(`Wrote ${RS_OUT}`);
  }
}

main();
