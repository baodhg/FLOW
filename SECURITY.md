# Security policy

## Report a vulnerability

Use [private vulnerability reporting](https://github.com/baodhg/FLOW/security/advisories/new). Do not open a public issue or pull request.

Include the version or commit, your operating system, the steps to reproduce and what an attacker gains. Replace real secrets and private code with made-up values.

FLOW is maintained by one person in their own time, so there is no guaranteed response time. You will be told whether the report is accepted, and credited in the advisory if you want to be.

## Supported versions

FLOW is at an early stage and releases are source only. Only the latest commit on `main` receives fixes; `v0.2.0` does not.

## What counts

- Repository content, prompts or secrets sent anywhere other than the loopback address you chose.
- Files outside the chosen repository being read, for example through a symbolic link.
- Secrets, source code or prompts written to the log.
- A repository, a model reply or a model server making FLOW run a command or write a file.

## Known limits

These are documented and not vulnerabilities by themselves:

- Secret detection uses patterns and can miss some formats. Please report a missed format as a normal issue, with a made-up value.
- FLOW Harness and the model server run as your own programs, without a sandbox.
- Text inside a repository can still influence what a model answers.
