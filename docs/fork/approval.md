# Answering approvals from outside the pane

cameronsjo/herdr-app#17. A blocked agent's prompt can be answered from a
shell, a mod, another client or a phone, without opening its pane and
without pressing keys blind.

```sh
herdr-app approval show t3
# {"terminal":"t3","kind":"permission","context":["Bash command","rm -rf build/"],
#  "complete":true,"question":"Do you want to proceed?",
#  "options":[{"n":1,"label":"Yes"},{"n":2,"label":"Yes, and don't ask again …"},
#             {"n":3,"label":"No, and tell Claude what to do differently (esc)"}],
#  "token":"9f2c4e…"}
herdr-app approval answer t3 deny --token 9f2c4e…
# {"terminal":"t3","answered":3,"label":"No, and tell Claude what to do differently (esc)"}
```

**It only denies a permission prompt** (CAM-2611). Any process running
as you can run this command, and no session approves anything. On a
`permission` prompt, or a menu whose program says no kind, `answer` presses
only the prompt's one plain deny, by `deny` or by its number. `approve`,
`yes`, `allow`, any other number, or any answer on a prompt with no plain
deny (cut off at the top, or two denies) exits 2 and presses nothing.
Approve in the agent's pane or on the Astrolabe card. A `question` still
takes any option by number. Two limits, both under Limits below: "plain
deny" is read from the label on screen, and a key the core is still holding
when the prompt changes lands on the next one, which can be a yes.

- `show` works only while the terminal's program reports `blocked`, and,
  when the program says what it is blocked on (OSC 7501 `kind`), only for
  `permission` or `question`: a sign-in (`auth`) or a kind this doesn't know
  is answered in its pane (exit 3). A program that says no kind is read from
  its screen alone. It reads the screen (`terminal.read`) and finds the
  numbered menu nearest the bottom: options `1.` to `N.` (or `1)`), two to
  nine of them, with at most six lines under them. A line indented deeper
  than the options (a wrapped label, a description) joins the option above
  it. Boxes and selection markers (`❯`, `›`) are ignored, and control, bidi
  and zero-width characters are dropped, as are variation selectors (U+FE00
  to U+FE0F), so an emoji in `show`'s output may come back in its text form.
  The line above the options is the question. All the lines above that, up
  to the panel's top edge, are its context: for Claude Code's Bash prompt,
  the whole command. A top edge is a box's top (`╭───╮`, `┌───┐`) or a `───`
  rule that starts in column 0 and spans the pane (its width from
  `terminal.get`; without one, a rule at least as wide as everything under
  it). Claude Code draws its prompt's rule that way and indents what it
  shows, so a `---` line, a box's bottom, or a rule or box inside the
  command is never the edge. `complete` is false when no top edge was found
  on screen, so part of what is asked may be scrolled off.
- The token is a hash of the terminal, its turn (the core counts one each
  time the agent stops working, so the next prompt after an answer is a
  new turn), the context, the question and the options. A token names one
  prompt: an answer meant for `git status` can't approve a `git push
  --force` that shows the same question and options. The token is a
  freshness check, not a password: anything that can read the terminal can
  work it out.
- `answer` reads the status and the screen again and presses the option's
  number key (`terminal.keys`) only if the terminal is still blocked and
  the token still matches. The answer is a number or `deny`; `approve`
  is always refused. `deny` is the one that starts with no,
  deny or reject and sets nothing for later (not "No, and block this host
  in the future"). On a prompt
  that isn't `complete`, nothing on a permission prompt is answered from
  here, and `deny` on a question refuses: read it in its pane.
  A `question` takes only a number.
- `answer --wait <secs>` stops waiting for the key after that long and
  exits 4: the key stays queued in the core (see Limits). Without it,
  `answer` waits as long as someone keeps typing in the pane.
- It uses the core the window uses (the configured one, else the usual
  install places), and starts it if it isn't running.
- Output is JSON on stdout, errors on stderr. Exit codes: 0 done; 1 the core
  failed; 2 usage, an answer that names no option (or `approve`/`deny`
  on a question), or anything but the plain deny on a permission prompt; 3 nothing to answer, a kind this doesn't answer, or a
  stale token (run `show` again); 4 the key was pressed but the agent had
  moved on, or `--wait` ran out with the key still queued (see below).

## Limits

- The menu is read from the screen, so this works for agents that number
  their choices (Claude Code, Codex). A prompt without numbers has to be
  answered in its pane. The tests carry live captures of Claude Code
  2.1.328's Bash and Edit prompts (`src/fork/fixtures/`).
- Codex draws its approval panel with no top edge (its source,
  `codex-rs/tui/src/bottom_pane/approval_overlay.rs`, renders a title, the
  command and the options with no rule or box), so its prompts are never
  `complete`: nothing on a Codex permission prompt is answered from here. Codex wasn't
  captured live.
- A box's side comes off a line only when the line has one at each end,
  drawn with `│`, `┃` or `║`. A menu framed in ASCII `|`, or a box clipped
  on its right side (a pane narrower than the panel), has no option lines
  that parse, so `show` doesn't find that menu: it finds nothing to answer
  (exit 3), or, when another numbered list on screen has at most six lines
  under it, reads that list instead. Answer such a prompt in its pane.
- Key delivery goes through the core's quiet gate: if a person typed into
  that terminal in the last ~3 s, the key waits until they stop, however
  long they keep typing. `answer` waits with it so it can check the result.
  Stopping `answer` (Ctrl-C, a lost connection) does not cancel the key: the
  core still presses it 3 s after typing stops, on whatever prompt is
  showing then. The check runs before that wait, so a person who answers in
  the pane meanwhile moves the agent on, and the key lands on whatever
  comes next. `answer` catches some of these afterwards and exits with 4:
  when the core says the agent was no longer blocked, or its turn (the core
  counts one each time the program's status leaves `working`) had moved
  on. It can't catch an agent that goes from one prompt straight to the
  next without reporting `working` in between (Claude Code does with
  parallel tool calls: if a person answers the first prompt in the pane
  while the key waits, the key answers the second, and `answer` still
  exits 0 with the first prompt's label), and it can't take a key
  back. herdr-core would close this by cancelling a `terminal.keys` call
  when its connection closes (as it does for `terminal.send`) and by
  pressing only if the turn still matches; it does neither today, and that
  change belongs upstream.
- A program that reports no `kind` is read from its screen alone and is
  treated as a permission prompt: only its plain deny goes through. A
  question it asks has to be answered in its pane.
- Any process running as you can call this, as it already can call
  `hc keys`. That is why `answer` only denies: an agent told to unblock
  another agent can deny its prompt or answer its question, not say yes
  for it here. Four gaps stay open. Pressing a key with `hc keys` directly
  is not stopped. A key still queued in the core (above) lands on whatever
  prompt shows next, so a deny meant for a two-option menu can press `2`
  on a three-option one, which may be a yes. And "plain deny" is the label
  as drawn: a program that draws a yes worded as "No, …" gets it pressed.
  The kind is the program's own report too: a permission prompt reported as
  `question` takes any number.
- Holding approvals in an agent's permission hook (Claude Code's
  `PermissionRequest`) until `answer` replies is not built:
  cameronsjo/herdr-app#37.
