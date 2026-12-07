// FORK(astrolabe-session): Thin mod hosting the native GPUI `sessionView(id)`
// component from `herdr-native`. No session text, prompts, or stream events
// pass through mod JavaScript.

import { View, div } from "gpui-kit";
import { sessionView } from "herdr-native";
import { props } from "herdr";

export default class AstrolabeSessionPane extends View {
  render() {
    const id = props()?.session ?? "";
    return div().size_full().child(sessionView(String(id)));
  }
}
