# What a skill hub does

wolf-pack reproduces a skill hub: one place where a team's agent skills are catalogued, reviewed,
found and installed into the clients people actually use. The first hub this design comes from
kept its catalogue in Notion and its skills in a git repository; wolf-pack keeps the catalogue in
AllSource and accepts skills from any source. This page lists every capability that hub had, and
the ones next to it, so none is lost in the move. Each section ends with what wolf-pack must do.

Terms: an **entry** is one thing in the catalogue (a skill, a hook, a plugin, an output style, an
MCP tool). A **source** is where an entry's files live. A **client** is the agent app that runs it
(Claude Code, Claude Desktop Chat or Cowork, claude.ai, Codex CLI, IDE or desktop app).

## 1. The catalogue

Each entry carries:

| Field | What it holds |
|---|---|
| name, tagline, description | what it is, one catchy line, and when to use it |
| kind | Skill, Hook or Plugin |
| contains | Skill, Hooks, Output style, MCP tool, Binary |
| status | Proposed, Draft, Stable, Deprecated |
| review | the curator's verdict: In review, Changes asked, Accepted, Declined |
| works with | the clients it runs in |
| requires | tools it calls: a CLI, a connector, a browser extension |
| tags | topic labels for browsing |
| owners | who answers for it |
| source | where its files live |
| install | how a person installs it, per client |
| need | who needs it, for which recurring task, and the evidence it ran (kept, not shown) |
| card, cover, demo | gallery art and a recording of one real run |

**wolf-pack:** the same fields, as events and a projection in AllSource (see the design doc).
`works with` and an audience (who it is for) are first-class, because routing and scoping filter
on them.

## 2. Submission and review

People submit an entry with its need and evidence; a curator reviews it against written criteria,
asks for changes in comments, and accepts or declines. Accepted entries move into the catalogue.
Comments are answered one by one, and a reviewer's thread is resolved by the reviewer.

A duplicate check runs on request: each submission's description is embedded and compared with
every catalogue entry. Measured on the first hub: a rewrite of an existing skill scored cosine
0.51 against it, a related but different skill 0.41, an unrelated one at most 0.33. The check
reports "possible copy" at 0.45 or more and "overlaps" from 0.38; the curator decides.

**wolf-pack:** submission, review, comments and verdicts are events on the entry's stream, so the
history is the audit trail. The duplicate check runs on every submission, not only on request.

## 3. Grading

A written standard grades any skill on ten axes (trigger precision, signal density, verifiable
steps, scope, and others), with grade bands and caps, and measures lift with eval runs. Graders
disagree, so the standard was itself tuned by measuring how often three independent graders agree.

**wolf-pack:** grades are events too, each with its grader, so a catalogue view can show the
latest grade and how it moved.

## 4. Publishing

A skill in a git repository links to rules and reference files outside its folder. Publishing
builds a self-contained archive: the skill folder, plus every file it links to, followed
recursively, with links rewritten where the layout changes. A link to another skill becomes that
skill's catalogue address, which must exist first. A dead link stops the publish. The archive is
deterministic: one commit gives the same bytes. A registry remembers each published entry's id.

**wolf-pack:** the archive is content-addressed and recorded as a release event carrying the
source commit, so "which version is in the catalogue" is a query, not a convention.

## 5. Sync into the graph

A one-way sync copies the catalogue into a knowledge graph that routing reads. Rules it kept:

- The catalogue is the source of truth; nothing writes back to it from the graph.
- Each field has a merge policy: lists are whatever the source says now (a removed tag stays
  removed); text fields prefer the curator's import over an agent's guess.
- Every write records the page it came from, so provenance answers "where did this value come from".
- A partial read must not delete: the sync stops when the read is incomplete, and asks before
  forgetting more than a quarter of the entries.
- A read-only replica must be detected before the first write, not after a half-sync.

**wolf-pack:** with AllSource as the catalogue's own store, this sync disappears: Prime's nodes are
a projection of the same events. What remains is embedding each entry and keeping the vectors
current.

## 6. Discovery and routing

A router skill takes a request in the user's own words and picks one entry:

1. Filter to live entries that work in this client.
2. Rank by cosine similarity between the request and each entry's embedded text (name, kind,
   tagline, description, tags). Rank on the raw cosine, not a blended score: recency and graph
   proximity lift unrelated entries.
3. Below a floor (0.22 on the first hub), no entry fits. Within a gap (0.03) of the runner-up,
   ask the user which. Otherwise use the best.
4. List what the entry requires, then load it: fetch its instructions on demand, or install it
   after asking.
5. Without the graph, fall back to reading the catalogue directly and judging descriptions.

Measured with 17 entries: requests with a right answer put it first in 8 of 8 (cosine 0.27 to
0.64); requests with none peaked at 0.18. The thresholds need re-measuring as the catalogue grows.

Two lessons: a client with many installed skills can pick a look-alike for a plain request (a
personal "feature-spec" skill beat the catalogue's "spec-writing"), so naming the skill the first
time is the reliable path; and a headless client may refuse MCP calls it cannot get approval for,
which silently forces the fallback.

**wolf-pack:** the router ships as a skill in every client's marketplace, reads Prime, and keeps
the fallback.

## 7. Client awareness

The router names its client before anything else, because entries and installs differ:

| Client | Install | Runs hooks and output styles |
|---|---|---|
| Claude Code (terminal, Desktop Code tab) | `claude plugin install <plugin>@<marketplace>` | yes |
| Claude Desktop Chat, Cowork, claude.ai | Customize → Plugins (no shell) | no |
| Codex CLI, IDE, desktop app | `codex plugin add <plugin>@<marketplace>` | no |

It never offers a hook or output style outside Claude Code, and it asks before installing.

**wolf-pack:** the client table is data, not prose in a skill, so a new client is a row.

## 8. Audience scoping

Not everyone should see every entry. Developer skills were kept out of non-developers' way in
three layers: route instead of install (only the router is installed; entries load on demand);
bundle many developer skills into a few plugins; and, with an admin, install bundles per group and
hide them from others. The router offers developer bundles only in a developer session, proxied
as "Claude Code or Codex, inside a git repository".

**wolf-pack:** audience is a catalogue field and a router filter; the session proxy is the default
when the client does not say who the user is.

## 9. Distribution: marketplaces

Entries reach clients as plugins in marketplaces generated from the catalogue:

- **Claude** reads `.claude-plugin/marketplace.json`. It has no display title: the marketplace
  `name` is the heading people see and the suffix in every install id, so choose it once.
  Plugin `displayName`, `author` and `description` show in listings; a plugin icon shows only in
  Anthropic's public directory. A plugin's `version` pins installs until it changes.
- **Codex** reads `.agents/plugins/marketplace.json` first and the Claude file as a fallback. It
  shows `interface.displayName` as the marketplace title, and a root `plugin.json` with
  `extensions.com.openai.interface` (display name, developer, brand colour, logo, icon). It
  clones a marketplace with a 30-second limit, so a large repository needs a sparse add listing
  the marketplace file and each plugin folder.
- **Organisation-wide:** a Claude organisation Owner syncs a private GitHub marketplace once and
  sets each plugin to hidden, available, installed or required, per group. A ChatGPT workspace
  admin imports the same repository and sets an installation policy per role.
- Removing a Claude marketplace uninstalls its plugins and deletes their data, so renaming one
  needs a migration that records each plugin's enabled state first. A marketplace already
  declared in settings under another source makes Desktop's "Add marketplace" fail.

**wolf-pack:** both marketplace files, every plugin manifest and the sparse-add list are generated
from the catalogue, so they cannot drift from it or from each other.

## 10. Bundling

A plugin that ships skills from a repository carries copies, because organisation sync delivers
only committed files. The copies mirror the installed layout (skills beside the rules they link),
so links work unrewritten; a link out of the bundle fails the build; a freshness check fails
when a copy differs from its source. A changed copy needs a version bump to reach installs.

**wolf-pack:** bundling is a build step over the catalogue's releases, and the freshness check is
a gate.

## 11. Usage

A hook in the router's plugin logs each skill run (name and time only) to a local file; the sync
folds the counts into the catalogue as invocations and last-used. Counts are per machine; two
machines syncing into one tenant overwrite each other unless they append.

**wolf-pack:** usage is an event stream per user and client, so counts add up across machines and
"unused for 30 days" is a query.

## 12. Context hygiene

Every installed skill, rule, plugin and connector costs context before the first prompt. A
monthly audit measured one session at about 49k tokens across 360 items, 97 unused in 30 days,
and cut it 17% in four approved changes.

**wolf-pack:** the usage stream feeds the same audit, per user, and the router's "install only
the router" default keeps the baseline small.

## 13. Presentation

Each entry has a gallery card, a page cover and a short page body, rendered from structured text
so they can be rebuilt when the skill changes. Branding (display names, author, icon, brand
colour) applies across both clients.

**wolf-pack:** cards and pages render from the catalogue projection.

## 14. Gates

Checks the first hub needed, each from a real failure:

- the Codex marketplace lists only plugins Codex can run, all of them also in the Claude one;
- each plugin's two manifests agree on name and version;
- the documented sparse-add list matches the Codex marketplace;
- every skill link resolves in the installed layout;
- bundles match their sources;
- a changed plugin raises its version;
- every check is wired into whatever actually runs. Two checks once existed only in a local
  "run all" target that the pipeline never called, which let a broken marketplace reach the trunk.

**wolf-pack:** runs no CI; `task check` and the git hooks are the gates. Most of these become
impossible by construction (generated files), and the rest are
gates from the first commit.
