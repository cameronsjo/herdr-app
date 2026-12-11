// FORK(session-timeline): the Timeline pane's rules. Pure: no herdr import, so bun tests them
// without a host.

// The terminal label a Claude Code status line sets to its transcript's path:
//   hc label "$HC_TERMINAL_ID" transcript_path="$(jq -r .transcript_path)"
// Any process can set a label; the native list checks the path's shape before reading it.
export const LABEL = "transcript_path";

// The agent's terminal entry, by its address.
export const terminalOf = (terminals, address) => (address ? terminals.find((t) => t.address === address) ?? null : null);

// The transcript path the terminal's label names, trimmed, or "".
export function transcriptOf(terminal) {
  const v = terminal?.labels?.[LABEL];
  return typeof v === "string" ? v.trim() : "";
}

// The pane's heading: the agent's pane name, else its tab's name unless that is only its number,
// else its title, else its address.
export function agentName(agent, address) {
  if (!agent) return address || "No agent";
  const tab = agent.tab_name && !/^\d+$/.test(agent.tab_name) ? agent.tab_name : null;
  return agent.pane_name || tab || agent.title || agent.program?.name || agent.address || address;
}

// Why the list can't show, or null when it can.
export function blocker({ agent, on, path }) {
  if (!agent) return { title: "No agent in this tab", body: "Open the Timeline from a tab that has a Claude agent." };
  if (on) return { title: "Only on this Mac", body: "The Timeline reads transcripts on this Mac; this agent runs on another machine." };
  if (!path) {
    return {
      title: "No transcript for this agent yet",
      body: `Your Claude Code status line sets it. Add: hc label "$HC_TERMINAL_ID" ${LABEL}="$(jq -r .transcript_path)"`,
    };
  }
  return null;
}

// Minutes to add to UTC for this machine's clock now.
export const utcOffsetMinutes = (date = new Date()) => -date.getTimezoneOffset();
