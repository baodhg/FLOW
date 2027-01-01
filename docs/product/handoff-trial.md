# README handoff trial

This sheet defines the sample task and pass rules for the two independent onboarding trials in [issue #397](https://github.com/baodhg/FLOW/issues/397).

## Before either trial

Record the full FLOW commit and the SHA-256 of this sheet from that commit. Give both participants the same commit and sheet. Each must be new to FLOW, use their own Mac and start with a fresh FLOW checkout. They can use the [English README](../../README.md) or [Vietnamese README](../../README.vi.md) as their only FLOW guide. Each participant uses their own authorized Claude Code and Codex accounts. Use the synthetic repository below for all agent tasks.

## Sample repository

Create this repository outside the FLOW checkout. The setup only supplies the starting files for the exercise.

```sh
sample_root=$(mktemp -d)
git init -b main "$sample_root/handoff-sample"
cd "$sample_root/handoff-sample"
printf '# Handoff sample\n' > README.md
printf 'alpha=pending\n' > alpha.txt
printf 'beta=pending\n' > beta.txt
git add README.md alpha.txt beta.txt
git -c user.name='Trial Fixture' -c user.email='fixture@example.invalid' -c commit.gpgsign=false commit -m 'Add sample files'
```

## Tasks and pass rules

| Step | Task | Pass evidence |
|---|---|---|
| 1 | Build FLOW Desk from the fresh checkout and open the sample repository. | Desk opens and shows `handoff-sample`. |
| 2 | Open one Claude Code session and one Codex session in separate worktrees of the sample repository. | Desk shows both sessions. Each has a distinct worktree and branch. |
| 3 | Ask Claude to change only `alpha.txt` to `alpha=checked`. Save and review a handoff from Claude that records the completed alpha change and tells the next agent to set `beta.txt` to `beta=checked` in its own worktree. Pass that handoff to Codex. | The alpha change appears in Claude's worktree. A saved FLOW handoff was opened and its reviewed export carried the completed change and the next task to the Codex session. |
| 4 | Have Codex continue from the first handoff. Save and review a return handoff from Codex with both changes and a request for a summary. Pass it to Claude and ask Claude to continue from it without editing. | The beta change appears in Codex's worktree. A saved return handoff was opened and its reviewed export reached the Claude session. Claude's reply identifies both changes and their worktrees. |
| 5 | Use Desk to identify who made each change. | The participant assigns the alpha change to Claude and the beta change to Codex, with the correct worktrees. The sample repository's original worktree has no changes. |

Use the handoffs to carry the task details in steps 3 and 4. Keep both worktrees and sessions available through step 5 so the changes can be checked. Stop at a blocker and record what you tried and where the README stopped helping. Record any request for help and any action in the wrong worktree, even if you later recover.

## Record and follow-up

Record the participant code, trial date, full FLOW commit, sheet hash, README language, macOS version, chip family, and Git, Rust, Node.js, Claude Code and Codex versions. For each step, record elapsed time, result, any error or detour, and whether help was used. Ask for consent to publish anonymized notes. Leave out names, account details, personal paths and full agent logs.

A participant passes when all five steps meet their pass rules without help or actions in the wrong worktree. The issue requires two independent passes with permission to publish the anonymized notes.

Record each point where a participant got stuck, requested help or used the wrong worktree, and link the issue filed for it. Correct both READMEs based on the findings. Repeat each corrected step on the revision that contains the fix and link the retest to the original observation and the README pull request.
