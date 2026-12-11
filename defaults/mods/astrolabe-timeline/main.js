// FORK(session-timeline): the Timeline pane. What the person asked one Claude Code session, live:
// one row per message, the PRs and issues each made, and compactions. Herdr draws the list
// (`sessionTimeline` from `herdr-native`) and reads the transcript in Rust, so no transcript text
// passes through this mod. This mod draws the header and finds the transcript: the agent
// terminal's `transcript_path` label (timeline.js).
//
// Open it with `pane.split {direction, pane, mod: "astrolabe-timeline", props: {agent, on?}}`; the
// tab row's Timeline toggle does.
import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { sessionTimeline } from "herdr-native";
import { agents, props, terminals, theme } from "herdr";
import { agentName, blocker, terminalOf, transcriptOf, utcOffsetMinutes } from "./timeline.js";
import { TEXT, RADIUS } from "./tokens.js";

export default class Timeline extends View {
  render() {
    const p = props() ?? {};
    const t = theme();
    const address = typeof p.agent === "string" && p.agent ? p.agent : null;
    const agent = address ? agents().find((a) => a.address === address) ?? null : null;
    const path = transcriptOf(terminalOf(terminals(), address));
    const stop = blocker({ agent, on: typeof p.on === "string" && p.on ? p.on : null, path });
    const head = h_flex().id("timeline-head").h(44).flex_none().px(16).gap(8).items_center().border_b(1).border_color(t.border)
      .child(div().flex_1().min_w(0).truncate().text_size(TEXT.body).font_medium().child(agentName(agent, address)))
      .when(!stop, (el) => el.child(h_flex().flex_none().gap(6).items_center().text_size(TEXT.meta).text_color(t.done)
        .child(div().size(6).rounded(RADIUS.pill).bg(t.done)).child("Live")));
    const root = v_flex().id("astrolabe-timeline").size_full().min_h(0).overflow_hidden().bg(t.background).text_color(t.foreground).child(head);
    if (stop) {
      return root.child(v_flex().id("timeline-empty").p(16).gap(6).text_size(TEXT.meta)
        .child(div().text_size(TEXT.body).font_medium().child(stop.title))
        .child(div().text_color(t.dim).child(stop.body)));
    }
    return root.child(div().flex_1().min_h(0).child(sessionTimeline(path, utcOffsetMinutes())));
  }
}
