---
title: Routines
---

A routine is a prompt or a [workflow](/workflows) that Rho runs in a folder with nobody attached. Each run is a session of its own, which you can open, follow and answer like any other. The [daemon](/daemon) runs it, so nothing of yours needs to stay open, and a run goes on after the daemon restarts.

Nothing starts a routine by itself yet. `rho routines run` starts one.

## Commands

| Command | What it does |
| --- | --- |
| `rho routines` | List the routines, and what each needs. Add `--json` for JSON. |
| `rho routines new <id> <prompt>` | Write a routine, which is off. `-` as the prompt reads it from stdin. |
| `rho routines show <id>` | Show what a routine does, and its latest runs with their sessions. Add `--json` for JSON. |
| `rho routines on <id>` | Show what the routine will do unattended, and turn it on once you say yes. |
| `rho routines run <id>` | Run it once now, whether it is on or off. |
| `rho routines off <id>` | Turn it off. A run that waits is dropped, and one at work goes on. |
| `rho routines remove <id>` | Delete it. Its runs' sessions stay. |

```bash
rho routines new nightly-tests \
  --folder ~/code/app \
  --permission-mode auto \
  --worktree \
  "Run the tests. Fix what fails, and say what you changed."
rho routines run nightly-tests
```

`new` takes these options:

| Option | What it sets |
| --- | --- |
| `--title <title>` | What lists call it. The id without one. |
| `--folder <dir>` | Where its runs work. The current directory without one. |
| `--agent <agent>` | The [agent](/subagents) its runs are. The default agent without one. |
| `--permission-mode <mode>` | The [permission mode](/configuration/permissions) its runs open in. Without one, the mode your new sessions open in now. |
| `--worktree` | Give each run a [git worktree](/daemon#sessions-in-worktrees) of its own. |
| `--needs-mcp <server>` | An [MCP server](/integrations/mcp) its runs can't do without. Repeat it for more. |
| `--workflow <name>`, `--inputs <json>` | Start this workflow of the folder, with these inputs, in place of a prompt. |

The project's hooks, agents, plugins and OpenAPI tools load in its runs only if you trust them when you write the routine, with the same `RHO_TRUST_PROJECT_*` variables as [any session](/daemon#environment).

## What you agree to

A routine acts for you while you are away, so Rho shows you everything it will do before its first run and before you turn it on: the folder, the agent, the permission mode, what it trusts, the MCP servers it needs, and the whole prompt or the workflow's source. Only you can say yes, at a terminal: Rho refuses a command an agent runs.

When any of that changes, such as its workflow's source or the file of an agent of yours that it runs as, the routine stops until you agree again. `rho routines` then shows it as stopped, and `rho routines on <id>` shows what it was before and what it is now. An update of the agents that come with Rho doesn't stop it.

A routine also stops while something it names is missing, such as its folder, while your login shell gives no environment, or while an MCP server it needs is not ready. It goes on by itself once that is settled. What was asked for meanwhile waits.

## MCP servers

A routine's runs get the [MCP servers](/integrations/mcp) in your config and in your plugins. A server that only your editor passes to its own sessions is not among them. An agent on another runtime, such as Claude Code, gets none from Rho.

Name those a run can't do without with `--needs-mcp`. Before you turn the routine on, Rho starts each once and shows how it is, with the way to fix one that is not ready, such as `rho mcp secret set` for a missing secret or `/mcp login` for a sign-in. The routine stays off until all are ready. The other servers its runs can use are listed too, since its agent may call them.

A run sends nothing to its agent until each needed server connected. If one did not, the run waits, and Rho tries again. When a secret or a sign-in is missing, `rho routines` shows the routine as stopped at once. When a server only fails to start, it shows `trying again` for the first 10 minutes, and tries stay between a minute and 15 minutes apart.

## Runs

One run works at a time. Asking for another while one works makes it wait, and at most one waits: asking again joins it.

Nobody attached means nobody answers. In a permission mode that asks, a run that asks for an approval or has a question waits, and shows as `needs you`. Open its session to answer. Runs share [`agent_concurrency`](/configuration#behavior) with subagents, so a run may wait for a slot.

A run's commands get the environment of your login shell, since no client is there to send one.

### When the daemon stops

A run asked for is saved before anything of it starts. When the daemon stops or crashes, the next one goes on where the last left it: a run that had not begun starts, one that had begun continues in its session, and neither starts twice. A run that got no further between two restarts in a row fails, so one that takes the daemon down can't do so forever.

## From other agents

The [MCP server](/mcp-server#tools) has a `routines` tool once the machine keeps a routine. It lists, shows, runs, turns off and removes them. Writing a routine and turning one on stay with you.

Routines are kept in `~/.rho/daemon/routines.sqlite3` on the machine they run on.
