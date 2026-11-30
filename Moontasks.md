# Moontasks

`moontasks` opens a sprint board over the repo. `moon` and `moonshell` reach the same
board from the command palette, in a tab of their own.
Each card is a task with an agent behind it: name a task, and `[start]` puts an agent to work
on it in the repo.

| | |
| --- | --- |
| the box over the columns | filter the board: every column shows the cards whose title, tags or notes hold what you typed, and hides the rest |
| `⌘F` on the board | put the keyboard in that box; Escape empties it |
| `board … [start]` over the columns | start an agent or a shell that is the board's own rather than a card's - to work on the board itself, or on something no card is about. What it started is listed before it the way a card lists its runs: click one to bring its tab back, `stop` and `resume` an agent, the mark at the end closes it. Closing the tab leaves it running |
| drag a card | move it between columns, and put it where you drop it: the cards make room as you go and the column keeps that order |
| drop a card onto the middle of another | make it that card's sub-task, linked from that card's `subtasks` folder: drawn under it, set in 8px from both edges of the column, and moved with it to other columns. Dropped among sub-tasks it joins them; dropped anywhere else it is a card of its own again |
| `cmd+click` a card | mark it, or take the mark off - anywhere on the card, buttons and all |
| `shift+click` a card | mark the run of cards between it and the last one clicked |
| Escape, or a click on the board beside the cards | let the marks go |
| drag a column by its heading | move the column, cards and all |
| click a card's title | open the task's own pane: its title and notes, and what it can start |
| `⌘F` on a task's pane | find in its notes: the matches are marked in the box, Enter and shift+Enter step through them, and Escape puts the bar away with the keyboard back in the notes and the match it stopped at selected |
| double click a card's title | rename the task |
| double click a heading | rename the column |
| `+` on a column's heading | write a new task, for the top of that column; `[create]` on that pane makes the card |
| `+` under a column's last card | the same, for the bottom of it |
| `+` at the right-hand end | add a column |
| `[start]` at the foot of a card | everything a card starts, on the one menu: a review of the repo in a tab, a shell inside the task, an agent, or `file…` to put a file of the repo on the card |
| `[tags]` beside it | the box the card's tags are edited in: a pill apiece with the mark that takes it off, a place to type the next one, and the rest of the board's tags under it to be pressed on. Backspace with nothing typed takes the last pill off. A tag is a pill at the foot of the card, in a color its own letters settle on, so `bug` is the same color on every card |
| `right click` a card | the card's own menu: the task folder's path onto the clipboard, and a shell standing in that folder - which is where its notes and brief are, and where `[start]`'s shell is not, since that one comes up in the repo where the work is done |
| a running resource | click its name to bring its terminal back on screen |
| a card drawn in the accent color | a marked card: one you clicked, or the task whose tab was last in front, which is the same thing said twice |
| a file on a card | click its path to open it in a pane; the mark at the end takes it off the card, and leaves the file where it is |
| the notes under the title | the first lines of the task's `notes.md` — click them to open the task's own pane with the keyboard in its notes box, ready to write |
| `[add notes]` | the same, on a task that has none yet |
| the id under a card's description | the task's issue in Linear, Jira, GitHub or GitLab, as that issue's id - `BM-3343`, `moon#12` - which a click opens in the browser. The link is written in `Tracker link` on the task's pane, and kept as `remote_task_tracker_url` in the task's `metadata.json` |

`[add notes]`, `[tags]` and `[start]` are a card's offers: they fade up when the pointer comes onto the
card and fade away again when it leaves, over a sixth of a second, and hold their rows while
they are out of sight — so a card at rest is its title and its description, and no card changes
height as the pointer crosses the column. A card whose `[start]` menu is up keeps them out,
because the menu hangs below the card and reaching into it takes the pointer off.

A filtered board is still the board: the columns keep their place and their names, a column
whose cards are all hidden says so rather than reading as an empty one, and a card can be
dragged from where the filter left it — dropped above a card showing, it lands above that card,
whatever is hidden between them. Creating a task empties the query, so the new card is on the
board rather than behind a filter that was typed before it existed.

A card being dragged leaves the place it came from and takes up the one it is being held over,
which the cards around it move aside for, so the drop changes nothing that was not already on
screen. What was carried is marked where it lands, which is how you find it again among the
cards it landed between - and it stays marked, rather than flashing and fading, because that
mark is the same one everything else on the board is picked out by. A column being dragged does
the same thing sideways.

## Marks, and cards moved together

There is one mark on the board and it means one thing: this card is picked out. A click on a
card marks it and opens its page - and the two keep each other, so a card let go of takes its
page with it. Only the page: a shell started in the task, or a file opened off its card, is a
tab of yours and stays until you close it. `cmd+click` marks another beside it. `shift+click` marks the
run between that card and the last one clicked, read down the column the two are in - among the
cards the filter is showing, so what is taken is what the eye sees between them. And a task's
own tab coming to the front marks its card, because that is the same thing said another way:
this is the task being worked in. One card marked is a task to read; several are a group to
drag. Escape, or a click on the board beside the cards, lets them go - and puts away the pages
they had open.

The two keys do two jobs: `shift` is the run key, `cmd` the one-card key - which is how a card
in the middle of a run is taken back out of it. While either is held the whole card is one
thing to click: a card is a stack of buttons, and a click meant to mark it must not press
whichever of them it landed on.

Picking up any marked card carries all of them, and they land in the column they are dropped on
as one run, in the order the board already had them. The card on the cursor says how many it is
bringing; the others are drawn where they are going, faint, as it is carried. A card picked up
with cmd or shift held joins the marks rather than replacing them - the keys that gather cards
are held down over the gesture that takes them somewhere. A card picked up with nothing held
and no mark on it goes alone, and becomes the mark itself.

A card is picked up anywhere on it, buttons included: a press that carries the card is the card
being moved, and one that stays where it went down is a click - on the card, or on the button
it landed on. That is measured in distance rather than time, so a slow, careful click is still
a click. A drag carries cards only when it began on one that was showing: a press on the board
beside them lets the marks go, wherever it wanders afterwards.

## Files on a card

`file…` on the `[start]` menu opens the file finder on the repo - the same one `cmd+P` opens -
and the file picked there goes onto the card and opens in a pane. A task usually has a handful
of files it is about, and this is where they are kept: the card carries the path, and clicking
it opens the file.

A file is written into the task's `metadata.json` the way an agent run is, so it is still on
the card after a restart, and a link is only made to a file that is in the working tree at the
time - a card is a way back to a file, and one pointing at nothing is worse than none. The
mark at the end of the row takes the file off the card without asking, because nothing is lost
by it: the file stays exactly where it is, and linking it again is one menu away.

## The columns

A board starts with TODO, IN PROGRESS and DONE, and they are yours from there: rename them,
drag them into another order, add your own, remove the ones you do not use.

A card names the column it is in rather than a place on the board, so moving a column moves
its cards with it and changes nothing about any of them. Renaming changes only what the column
is called — every card in it stays in it. A column still holding cards will not be removed:
it is the only record of where those cards are, so the board says to move them out first
rather than choosing somewhere for them.

A `+` opens a pane to write the new task on rather than a box on the board: the same pane a
card opens, with its title and notes empty and `[create]` standing where that task's `[start]`
will. `[create]` — or Enter in the title box — makes the card, and that very pane becomes the
new task's own, with its notes already written. Nothing is created before it is pressed, and
closing the tab instead makes nothing: a task's folder under `.moontasks` is named after its
title and keeps that name for good, so there is no task until there is a name for it. The `+`
that was pressed is the end of the column the card joins — the heading's puts it on top, the
one under the last card puts it at the bottom.

The column holds the place while you write: an empty card stands at that end of it from the
moment the `+` is pressed until `[create]` fills it in, outlined the way the hole a dragged card
leaves is, because it means the same thing — a card is going here. So the task is written with
its place on the board already in front of you, rather than turning up somewhere once it is
made.

One new-task pane is open at a time: pressing `+` again brings the one you are writing forward
rather than starting a second, and a card clicked while it is open opens beside it rather than
sweeping it away.

A card changes column only when you move it. Nothing the board or an agent does moves a card:
starting an agent, resuming one, attaching a session, an agent exiting - the card stays where
you put it.

The one thing the board does on its own is written in terms of a column, and it is pinned to
one a board starts with:

| | |
| --- | --- |
| `done` | where a card lets go of its shells |

It is pinned by id, so renaming that column or dragging it elsewhere keeps its part in the
rule and nothing changes. Deleting it turns the rule off rather than taking shells away in a
column nobody pinned it to.

The columns live in `.moontasks/board.json`, written the first time you change one. A board
without that file has the three defaults.

An agent that exits stops appearing as running the next time the board reads the folder. Its
card stays where you put it until you move it to DONE.

DONE reads newest first, and draws a dated line between its cards wherever the day changes —
`today`, `yesterday`, then `September 19` — so it reads as a record of what was finished when.
The day is the one the card was moved in on, written on the card as `entered_column_at_unix`;
a card moved before the board kept that gets no line of its own. A DONE column you sort by
title or by age keeps its cards but not the lines.

TODO draws lines that split it into days: `today` over its first card, `tomorrow` over
the first card today has no room for, then `in 2 days`, `in 3 days` and so on, a day's work
apart. A day's work is the median of how many cards arrived in DONE on each of the last
fourteen days that finished any, today left out because it is not over. Those days have to
hold ten cards between them, or there are no lines. The days after tomorrow are counted
rather than named, because a day here is a day that is worked.

Today is not a whole day, and has room for less as it goes by: the share of a day's work that
fits in the hours left, a day being eight hours long and ending at half past four - and never
more than a day's work less what today has finished already. Once the day has ended there is
no `today` line, and the column starts at `tomorrow`. When the day ends is the project's to
say, under `the day ends at` in its settings: it is written to `.moontasks.json` as
`"day_ends_at": "21:00"`, so a project worked on in the evenings ends later than the day job.

Today's line is yellow and the line of every day after it is blue, so a column that starts at
tomorrow does not read as one that starts at today. A TODO that does not fill a day says nothing about the room
left in it. `mark a day's work` on a heading's right-click menu turns the lines on or off for
any column. A board made before they existed is given them when it is
next read: every column called TODO that was never told either way.

Closing an agent's tab does not end it. A task's shells belong to the task and keep running
with nothing attached until the card reaches DONE, so you can close a noisy agent and come
back to it. `stop` ends one on purpose, and `resume` starts it again where it left off.

A run can be going with no shell of this window behind it: another moon on the machine owns its
shell - the window beside a `moon serve` - or its agent was started in a terminal of yours and
put itself on the task. Its row says it is going and offers neither `stop` nor `resume`, since
it is opened and ended where it was started; resting the pointer on it names the process. An
agent started outside a moon is known to be going by its own record of the sessions it has
open, which Claude keeps and the others do not.

The board is a folder in the repo, which is the whole of its state:

```
.moontasks/
  .gitignore          # ignores the whole board, written when the board is created
  board.json          # the columns, once you have changed them
  messageboard.txt    # the wire: the latest lines the agents posted to each other
  llms/               # moon's docs for the agents, one copy for the board, written over each time an agent starts
    request_review.md        # how an agent asks for a review: a file in reviews/requested/
    attach_files.md          # how an agent attaches a document to its task
    coordination.md          # what an agent that will change code is told about the wire
    tracker_link.md          # how an agent sets a task's tracker link, in metadata.json
  reviews/            # one .md per pull request; its folder is its status
    requested/  committed/  pushed/  deployed/
  board-task/         # the board's own task, on no column: what `board [start]` over the columns starts is a run of it
    metadata.json     # its agent runs
  fix-the-login-page-6f9c1e2a-…/
    metadata.json     # title, column, place in the column, tags, the agent runs and the linked files
    brief.md          # what the agents working here have been told
    notes.md          # the task's description and shared notes, shown on the card
    …                 # anything you or an agent puts here
```

Nothing about it is moon's alone: create a task with `mkdir` and a `metadata.json`,
move a card by editing the file, and the board picks it up on its next read.

A board is working state — running agents, scratch files, whatever an agent leaves in a task
folder — so it ignores itself from the moment it is created, and opening moon in a repo
leaves `git status` exactly as it was. To share the board with the rest of the team instead,
delete `.moontasks/.gitignore` and commit the folder; it will not come back.

## Hooks

A column can start an agent when a card arrives in it, and the board can start agents on a
schedule. Each one is a file, written from the board or by hand:

- `.moontasks/hooks/columns/<column id>.md` - one per column. Its pill sits at the right of the
  column's heading; hover a heading for `+` to add one.
- `.moontasks/hooks/board/<name>.md` - a schedule, made from the board's `[start]` →
  `schedule…`. Every minute, every hour at `:MM`, every day or on weekdays at `HH:MM`.

```text
---
every: weekdays
at: 08:30
start: claude        # codex, opencode, pi, minerve, shell, or a harness of yours
---
Read the board and say what moved since yesterday.
```

A column hook's prompt can say `{title}`, `{notes}`, `{from}`, `{folder}` and `{id}`; a
schedule's, `{date}`. Every firing starts a new run - on the card that arrived, or on the board
for a schedule - marked with the hook that started it, and opened like any other run.

- A card arrives whoever moves it: you, an agent's `moon tasks move`, a text editor.
- Hooks fire in the moon window last focused on the board, so their runs are where you can open
  them. With that window closed, any moon with the board open fires them, once.
- After 5 hook runs in a row on a card, hooks stop on it and the card says so; moving it
  yourself starts them again.
- A schedule missed while moon was closed runs when moon opens later in its day (or hour); days
  gone by are not made up for.
- What each hook did, or why it could not, is a line in `.moontasks/hooks/hooks.log`.
- `[run now]` in a hook's editor fires a saved hook once, as typed, and opens its run: a
  column's on the marked card in it or else its top card, a schedule on the board. It counts
  nothing toward the 5 in a row.
- A hook's agent run is closed once the agent has finished its turn (Claude says so after a
  minute at its box), and can be resumed from `past sessions`. A run asking a question or a
  permission stays open, and so does one you typed into: it is yours to close. Codex never says
  it has finished, and nor does a hook's shell: those stay open until closed.
- A hook run that has ended leaves the board, so an hourly schedule does not fill it up. Its
  hook's editor lists every run under `past sessions`, newest first, in the same rows a card
  draws its runs in, each marked with when it started. The pill shows a green dot while one of its runs is going.
- `view` on a past session opens what it did in a tab, starting nothing: Claude, Codex, Pi and
  Minerve from their own transcripts; a shell, a harness's command or OpenCode from what it
  printed, kept in `.moontasks/hooks/outputs/` for the last 200 runs. It opens without the file
  tree; `[files]` shows it.
- A hook's editor with unsaved edits asks before it closes, on Escape or a click elsewhere.

## Harnesses

A harness is something of your own to start on a task: a name and the command it runs. Add one
in the settings pane (`[+ harness]`), or in `~/.moontasks/settings.json`:

```json
"harnesses": [
  { "name": "opus-plan", "command": "claude --model opus --permission-mode plan" },
  { "name": "aider", "command": "aider --message-file {brief_file}" }
]
```

It is then offered wherever an agent is: a card's `[start]`, a hook's editor (`start: aider` in
its file), and the palette's quick task.

| the command | what runs | on the card |
| --- | --- | --- |
| starts with `claude`, `codex`, `opencode`, `pi` or `minerve` | that agent, started as moon starts it, with your arguments after moon's | an agent's run: recorded, resumed, sent comments |
| anything else | a line of your login shell, in the repo | listed with the task's shells while it runs; kept on screen if it fails |

| in the command | becomes |
| --- | --- |
| `{prompt}` | what it was started to do: a hook's prompt, a quick task's title, nothing from `[start]`. Also in `$MOONTASKS_PROMPT` |
| `{title}` | the card's title |
| `{brief}`, `{brief_file}` | the task's brief, and the file it is in |
| `{task}`, `{repo}` | the task's folder, and the repo |

- In a line of shell each value is quoted as one word, so write `{title}`, not `"{title}"`.
- An agent whose command has no `{prompt}` is told the prompt once it is up, as a hook's agent
  is. Any other command only gets it from `{prompt}` or `$MOONTASKS_PROMPT`.
- A name is lower case letters, digits and dashes, and none of moon's own (`claude`, `shell`…).
- Harnesses are yours, not the board's: a hook naming one this machine's settings lack does
  not start here, and its pill and `hooks.log` say so.

## Reviews

A pull request (or a branch to commit) is one file, `.moontasks/reviews/<status>/<name>.md`:

```text
---
task: fix-the-races-3c62…   # the card it is for
repo: repos/retro_encabulator
branch: fix-the-races
pr: 412
commit: 4d02f62             # optional: review this commit instead of the working tree
---
fix(encabulator): put the bearing races back

They were reversed.
```

Its folder is its status: `requested/`, `committed/`, `pushed/`, `deployed/`, and any folder you
add. `committed/` and `pushed/` follow git on their own: once the review's commit is made - the
one its `commit:` names, or a recent commit on its branch with its subject, which is then
written in as `commit:` - it moves to `committed/`, and once a remote branch has that commit,
to `pushed/` (back to `committed/` if the remote loses it). moon checks every 10 seconds while
the board is open. `deployed/` is yours to `mv` a file to. Boards from before have their
`reviewing/` files moved to `requested/` and their `done/` files to `committed/`.

A review is a row on its task's card, under a row that counts them: its subject, its status,
and a check once its commit is made. A click on it opens its pull request if it has one, else
the repo's diff, whose commit pane offers the file's message; the × deletes its file.

A row with a pull request names it and how it stands - `PR 412 open`, `PR 412 merged` - as `gh`
says, and has `view in moon` on its right-click menu, for the diff. A pushed review that gives
no `pr:` has it found and written in: by its `branch:`, or with no branch, by its commit.

There is no board of reviews: a review that names no task, or a task the board does not have,
is on no card. Deleting a task puts its reviews away with it, in its folder under
`.moontasks/.deleted/`.

## A card from the command line

```bash
moon tasks new "fix the races"
moon tasks new --appears-on 2026-11-02 "renew the certificate"
moon tasks list
moon tasks move IN PROGRESS
```

`--appears-on` keeps the card off the board until that day; it is `"appears_on"` in its
`metadata.json`. `list` prints the board's columns by name and, under each, its cards: the
task's folder and its title, and the day of a card still to come. `move` is run from a task's shell and moves that task's card to the column the
board shows under that name.

## The wire

Agents on one board tell each other what they are touching, from their task's shell. An agent
is asked to do this only when it is about to change repo files; research or a written document
needs no post:

```bash
moon wire post "rewriting src/terminal.rs and its tests"    # to every agent
moon wire post "@fix-the-races are you still in src/cli?"   # to one, typed into its shell
```

The first kind is kept in `.moontasks/messageboard.txt`, which `Tools › Wire` opens read-only;
the second is in the window's Messages.

## Agents from the command line

The board's agents can be listed, and a task's agent started, read and told something,
without the window, from the repo:

```bash
moon agent list                                       # every agent running on this board
moon agent start fix-the-races claude                 # in the window open on this repo
moon agent tell fix-the-races "start with the tests"  # typed into its box, and Enter
moon agent view fix-the-races                         # its screen
moon agent view fix-the-races --lines 80              # the last 80 rows it printed
```

The task is named by its handle, as on the wire. The rest is in `moon agent --help`.

### The board as an MCP server

`moon mcp` serves the board to an agent over the Model Context Protocol, on stdin and stdout:
what `moon tasks new|list|move`, `moon wire` and `moon agent` do from a shell, as tools, and
the rest of what a card has written on it - notes, tags, title, tracker link.

```sh
claude mcp add moon -- moon mcp                        # the board of the repo claude runs in
claude mcp add moon -- moon mcp --repo ~/prog/project  # a board named outright
```

| tool | does |
| --- | --- |
| `tasks_list` | the columns and their cards, by handle - `column`, `tag` and `matching` narrow it; the finished column is only counted unless asked for |
| `task_read` | one task whole: column, tags, folder, running agents, files, reviews, notes |
| `task_create` | a card, with `column`, `tags`, `notes` and `appears_on` if wanted |
| `task_update` | rename, move, `tags` / `add_tags` / `remove_tags`, `notes` / `append_notes`, `tracker_url` - any of them in one call |
| `wire_read`, `wire_post` | the last lines of the wire, and a line posted to it - or to `@handle` |
| `agents_list`, `agent_start`, `agent_view`, `agent_tell` | `moon agent`, as tools |

The server also hands a client the skill of using it - `skill://moontasks-interaction/SKILL.md`,
over the MCP Skills extension (`skills/list`, `skills/get`, `resources/read`): the rules, the
tools and the usual flows, written once in `src/cli/mcp/skills/` and built into `moon`.

An agent moon starts needs none of this: claude, codex, minerve and opencode come up with the
server already given to them, for that run alone and run from the moon that started them. Pi
speaks no MCP. In Claude Code a server disabled by name with `/mcp` stays disabled, this one too.

A task is named by its handle. A server started from a task's own shell takes that task when
none is named, and posts to the wire as it; one started anywhere else reads the wire and
cannot post. The board is the one on this machine: a remote board is not reached.

## What the agents are told

An agent started on a task does not have to be asked twice. It is given a brief — the same
text `brief.md` holds — naming the task, its folder, and asking it to say plainly when the
work is ready to be looked at. It is also pointed at `notes.md` there: the task's description
and shared notes, which the card shows and either of you may write.

The three take it three different ways, because that is what they each offer: Claude has a
system-prompt flag, Codex takes developer instructions as a config override, and OpenCode has
neither but reads a config out of the environment that can name files to load as instructions
— so it is handed one naming this task's `brief.md`. None of them is typed at: an agent's
input box does not exist yet at the moment a run begins, and what is typed then is dropped.
OpenCode's config is merged over your own rather than replacing it.

The card's title is then typed into its box, as if you had typed it: once the agent has
stopped printing, which is it having drawn an input to type into and being sat waiting — a
quarter of a second of silence, rather than a flat wait long enough for the slowest of the
three. Three seconds is the point where it types anyway. Nothing sends it. A title that is the
whole of what you wanted is one Enter away, and one that is not is there to be written over.
The Enter is never moon's, so an agent that was still asking whether it trusts the
folder loses the text rather than acting on it.

If you get there first it types nothing at all. A title arriving in the middle of a sentence
someone is writing is worse than no title, so the first keystroke of yours in that shell is
the end of it.

The brief also points at `.moontasks/llms/request_review.md`, which says how to ask for a
review. That folder is
the board's one copy of moon's docs for the agents, written over each time an agent is started
so it cannot drift from the moon that started it. When the task has a tracker link, the brief names its issue, and it points at
`tracker_link.md` there for how to set one: `remote_task_tracker_url` in `metadata.json`, which an
agent can write there as it can any file of the task. There is no `moon` command for it. It is a file rather than more of the brief because the brief is a system prompt on every
run of every task, and the format is read once, by the agent that has work to hand over.

The brief is worth its own file because it is the difference between an agent that knows which
task it is on and one that has to be told twice.

## What survives a restart

The shells are the server's, so they outlive the window: closing it and opening it again
finds the same agents still working. They do not outlive the server — a `moon serve`
that is restarted, or a native window that is quit, takes its shells with it. What survives is
the record of every run, so the board comes back with each one marked as ended and `resume`
available to start it again. For Claude that resumes the exact session, because moon
gives it the session id when it starts it; Codex and OpenCode are resumed by their own
reckoning of the most recent session in the repo.
