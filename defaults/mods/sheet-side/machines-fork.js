// FORK(astrolabe-machines): the footer's machines menu on the astrolabe layout (CAM-2542).
// That layout has no spaces list, so the menu takes over what the list's machine headers
// offered: each machine's state, the login command with Copy for a machine that needs a
// login, and Connect for one that was rebuilt or replaced. Connect is the list's own
// (spaces.js reconnect): `hc machine rm`, then `hc machine add` with the old target. Its
// progress is kept in shared state, not the popup's localStorage (keyed by the popup's
// props, which carry a new overlay id each time), so a Connect cut short after the remove
// still has a row to finish from when the menu opens again, after a restart too.
// Other layouts get upstream's menu unchanged. Reached from menus.js by marked seams.

import { checking, hc, layout, setShared, shared } from "herdr";
import { coreMachines } from "./spaces.js";

const KEY = "astrolabe.machines.reconnecting";

export function astrolabeMenu(shown = layout()) {
  return shown?.terminal_menu === "astrolabe-menu";
}

// spaces.js's rebuilt(): the core's own words for a machine whose core was replaced.
export function rebuilt(machine) {
  return machine?.state === "unreachable" && /^a different core answers there \("[^"]+"\)$/.test(machine.why ?? "");
}

export const loginCommand = (name) => `hc machine login ${name}`;

// The words a machine row shows at its right. Connected says nothing; a machine the core
// doesn't list yet reads as the list's "asleep".
export function stateWords(machine, repair) {
  if (repair) return repair.removed ? "removed" : "rebuilt";
  if (!machine) return "asleep";
  if (machine.state === "connected") return null;
  if (machine.state === "needs_login") return "needs a login";
  if (rebuilt(machine)) return "rebuilt";
  return String(machine.state ?? "asleep").replace(/_/g, " ");
}

// Read once per menu: a Connect still marked busy was cut off when an earlier menu closed
// (its task ends with the popup), so it can run again. Only plain records with a machine
// that has a name and a target are kept.
function load() {
  const v = shared(KEY);
  if (!v || typeof v !== "object" || Array.isArray(v)) return {};
  const out = {};
  for (const [name, state] of Object.entries(v)) {
    const m = state?.machine;
    if (!m || typeof m !== "object" || m.name !== name || typeof m.target !== "string" || !m.target) continue;
    out[name] = { machine: m, removed: state.removed === true, busy: false, error: typeof state.error === "string" ? state.error : null };
  }
  return out;
}

function save(repairs) {
  if (!checking()) setShared(KEY, JSON.parse(JSON.stringify(repairs)));
}

// The machine rows come first in upstream's list, one per name in `names` (null is this
// computer). Each remote row gets its state; a row that needs a login gets a Copy row under
// it, and a rebuilt one a Connect row. A Connect cut short after the remove (the machine is
// gone from the core) keeps a row of its own, so it can still finish.
export function withMachineState(view, items, names) {
  if (!astrolabeMenu()) return items;
  view.repairs ??= load();
  const core = view.coreMachines ?? [];
  // spaces.js's cleanup: a machine connected again (re-paired elsewhere, from the CLI) drops
  // its stored Connect, so a healthy machine never offers a remove.
  let repaired = false;
  for (const m of core) {
    const repair = view.repairs[m?.name];
    if (m?.state !== "connected" || !repair || repair.busy) continue;
    delete view.repairs[m.name];
    repaired = true;
  }
  if (repaired) save(view.repairs);
  const rows = items.slice(0, names.length);
  const rest = items.slice(names.length);
  const out = [];
  const extras = (name, machine, repair) => {
    const login = machine?.state === "needs_login" ? loginCommand(name) : null;
    if (login) out.push({
      label: view.copiedLogin === login ? "Copied" : `Copy: ${login}`, icon: "terminal",
      action: (cx) => { cx?.write_to_clipboard(login); view.copiedLogin = login; },
    });
    if (repair || rebuilt(machine)) out.push({
      label: repair?.busy ? "Connecting…" : repair?.error ? `Connect failed: ${repair.error}` : `Connect to the new ${name}`,
      icon: "server",
      action: (cx) => reconnect(view, machine ?? repair.machine, cx),
    });
  };
  names.forEach((name, i) => {
    const machine = name ? core.find((m) => m.name === name) : null;
    const repair = name ? view.repairs[name] : null;
    const words = name ? stateWords(machine, repair) : null;
    out.push(words ? { ...rows[i], hint: words } : rows[i]);
    if (name) extras(name, machine, repair);
  });
  for (const [name, repair] of Object.entries(view.repairs)) {
    if (names.includes(name) || !repair?.machine) continue;
    out.push({ label: name, icon: "server", hint: stateWords(null, repair), action: () => {} });
    extras(name, null, repair);
  }
  return [...out, ...rest];
}

// spaces.js reconnect, step for step. The machine's fields come from `hc machine ls` and go
// to hc as separate words; nothing is run through a shell.
export function reconnect(view, machine, cx) {
  const name = machine?.name;
  if (!name || !cx) return;
  view.repairs ??= load();
  if (view.repairs[name]?.busy) return;
  const state = view.repairs[name] ??= { machine, removed: false };
  state.machine = machine; // the fields of the latest click, kept for a retry once it is gone
  state.busy = true;
  state.error = null;
  save(view.repairs);
  console.log(`astrolabe-machines: connect ${name}: started`);
  cx.spawn(async (cx) => {
    try {
      const ask = async (args) => {
        const r = await hc([...args, "--json"]);
        if (r.code !== 0) {
          let error;
          try { error = JSON.parse(r.stdout || r.stderr).error?.message; } catch {}
          throw new Error(error || r.stderr || r.stdout || "Couldn't connect.");
        }
      };
      if (!state.removed) {
        await ask(["machine", "rm", name]);
        state.removed = true;
        save(view.repairs);
      }
      const m = state.machine;
      const args = ["machine", "add"];
      if (m.via) args.push("--via", m.target);
      else args.push(m.target);
      args.push("--name", name);
      if (m.session) args.push("--session", m.session);
      if (m.temporary) args.push("--temp");
      await ask(args);
      delete view.repairs[name];
      console.log(`astrolabe-machines: connect ${name}: done`);
    } catch (e) {
      state.error = String(e?.message ?? e);
      state.busy = false;
      console.log(`astrolabe-machines: connect ${name}: failed: ${state.error}`);
    }
    save(view.repairs);
    try { view.coreMachines = await coreMachines(); } catch {}
    cx.notify();
  });
}
