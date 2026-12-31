# AI Assistant

Use **Ask** to explain output. Choose **Agent** for tasks that call tools, inspect files or involve multiple steps. [Command completion](./terminal.md) and [translation](./translation.md) work without configuring this assistant.

## Ask your first question

1. Enable AI Assistant in **Settings → AI**, open **Models** and add or enable a provider profile. Fill in the API key and service address as required by the provider. For a local model, make sure its service is running.
2. Refresh the model list and **enable at least one model**. If the one you need is missing, enter the model ID supplied by the provider. Test the connection and apply the settings.
3. Open a local terminal. Press `Ctrl+Alt+I` (`Cmd+Option+I` on macOS) to open AI Assistant on the right. Start a new chat and choose **Ask** and the enabled model.
4. Start with “Please explain this message: File not found. Do not run commands.” After you receive a reply, select a short piece of non-sensitive terminal output, hold `Ctrl` (`Cmd` on macOS), right-click and, once ready to send, choose the explanation action under **AI**.
5. If the assistant replies with a command card, you can just read it. Check the target terminal and command before running it.

**What is sent and where?** A remote provider can receive your question, included context and relevant tool results. Accounts, quotas and fees depend on the service. Selections, recent output, referenced notes and files may contain private information. Review them first; filtering cannot reliably catch every secret.

## Run a task with Agent

- **Built-in Agent:** Use a model enabled above. Choose Agent and the built-in runtime. Start with confirmation before execution. In a test terminal, try “Check the name of the current directory and explain the result. Do not modify any files.” Review the target, action and arguments before approving a request.
- **External agent:** Add a supported adapter for an installed local program in the agent section of **Settings → AI**. Check the executable, installation and login, enable it and apply the settings. Switch the panel to Agent, choose the runtime and select a model if available. Configuring an external agent alone does not supply a model for Ask.
- **Target:** Check the session next to the input. Type `@` to choose a target. For similarly named sessions, also verify the host and connection state.
- **Monitor and stop:** Follow the plan, answer questions and approve or reject requests in the panel. **Stop** requests cancellation without undoing completed actions. If termination is unconfirmed, check the terminal.

## Troubleshooting

| Symptom | Check |
| --- | --- |
| No available model | Enable both a provider and a model and apply the settings. External runtimes have separate agent settings. |
| Request failed | Test the provider and then the model. Check the endpoint, proxy, model permissions and quota. For external agents, check sign-in too. |
| The answer missed the error | Check which terminal owns the selection and the terminal AI actions in settings. You can also paste a sanitized excerpt into Ask. |
| Task seems stuck | Look for an approval request, a question or a terminal waiting to become ready. If output is incomplete, timed out or uncertain, check the last step before retrying. |

## Conversations and context

New chats have separate context. When history is enabled, you can search or delete saved conversations. Opening a previous chat does not replay commands. The number of output lines sent to a model is separate from the number of summary lines shown in the terminal.

Supported files in the file browser have AI actions. These may be hidden for files over the configured size limit. Check the file and the receiving service before sending.

## Command cards and permissions

Review the command, arguments, target machine and working directory on the card. When available, the save action lets you reuse a command as a quick command.

### How the risk level is decided

The built-in assistant takes the higher of the model's reported risk and the local assessment. Low, Medium, High and Critical depend on the command, arguments and target. Listing a directory differs from changing permissions recursively. An unclassified command is not automatically low risk. [Risk checks for manual input](./terminal.md#command-risk-assessment) have a separate switch.

### Built-in Agent command execution policy

| Policy | Behavior |
| --- | --- |
| Confirm before execution | Each command prompts for review. Start here for a first task or when reviewing each step. |
| Smart approval | Only commands eligible for automatic execution and within the selected ceiling run automatically. Unknown, High and Critical commands require approval. |
| Fully automatic | Commands within scope can run directly, including high-risk operations. Risk labels do not stop execution. |

The built-in agent can read terminal output, list SFTP directories and read text. Available tools depend on the session and permissions. Local tools offered by an external agent have separate permissions from ZzClawTerm tools. Shell commands can also change files, so file-tool limits alone do not describe the full scope of a task.

## Advanced: external MCP

Ask and the built-in agent do not require public MCP access. Configure external MCP only to connect a separate client. Review the client, allowed sessions and approval policy. Copied client configurations may include access tokens; keep them out of public reports.

<details>
<summary>Client reference: session reuse, background commands and stopping jobs</summary>

Public external MCP has separate **Execution mode** and **Terminal result display** settings. Automatic is the default: `terminal_start` uses background `ssh_exec` for saved SSH connections and `inline_pty` for sessions, with an explicit `backend` overriding the default. Inline and Background override the client’s `backend`; background requires SSH. Inline saved connections reuse or open a terminal and return a session job containing the actual `sessionId`. Result display controls summaries in an associated terminal; jobs without a terminal remain available in the task panel. Codex and Claude Code launched inside ZzClawTerm retain their own execution policies.

`session_open` creates a new session by default. Set `mode: "reuse_or_create"` to reuse a connected, executable terminal from the same saved connection within the current scope. Names and addresses do not identify a saved connection. An explicit scope is never widened automatically.

Use `idempotencyKey` on session opens and terminal executions to recover the original operation after a lost response. Keys bind the client, tool and normalized parameters. Changed parameters conflict; confirmed failures require a new key. Expired keys cannot execute again, and a full ledger rejects new records.

`terminal_execute` accepts an explicit `timeoutMs`. If a client supports the job lifecycle and omits `timeoutMs`, an inline command with exit-marker capture has no execution deadline. After 30 seconds, `execution_pending` returns the `jobId` in its message for use with `terminal_poll` or `terminal_stop`. Unknown CLI and synchronous background commands retain a 30-second default execution timeout. For long work, call `terminal_start` with `sessionId`, `command`, and optional `backend`, `timeoutMs` and `idempotencyKey`. Omitting `timeoutMs` gives `inline_pty` no execution deadline. The default for `ssh_exec` is five minutes. Poll the returned `jobId` with `terminal_poll`, passing the previous `nextOffset`. Pages default to 16 KiB and use UTF-8 byte boundaries. `baseOffset`, `droppedBeforeOffset` and `sourceTruncated` describe lost output separately from pagination. Job status, remote exit evidence and terminal availability are separate fields.

The integrated client's legacy local background mode remains available, but rejects `returnJob: true`. Use `terminal_start` with `inline_pty` for a pollable local job.

The `inline_pty` backend preserves the current shell directory and variables. Only one automatic command can occupy a shell. Timeout, uncertain writes, cancellation or output loss require recovery before further automatic execution. Manually interrupt and inspect the shell, then use **Confirm shell is ready** in the terminal tab menu. A matching late END marker also confirms recovery. Ordinary output, time passing and Ctrl+C alone do not prove recovery. Commands are never replayed automatically.

SSH sessions may explicitly select `ssh_exec`, an auxiliary channel that does not inherit interactive shell state. `terminal_stop` sends at most one safe Ctrl+C or channel INT and never escalates to KILL. It distinguishes accepted, sent, confirmed, unconfirmed, manual recovery and invalid targets. EOF does not prove process exit. Stop remains unconfirmed after two seconds without exit evidence; reaching the execution deadline closes only the auxiliary channel.

An explicit job timeout can be one second through twenty-four hours. Rolling output limits are 4 MiB per job, 16 MiB per client and 64 MiB globally. Active limits are eight jobs per client and thirty-two globally. Completed results remain for ten minutes. Every poll, stop and result recovery checks owner and current scope. Startup approval grants access to that job's output. If credentials are revoked or owner recovery expires, the Host releases the unbounded capture. The user can recover the shell from the terminal tab.

The Host issues an in-memory recovery credential for reconnecting the same sidecar process. A sidecar restart cannot inherit previous jobs. Submitted jobs continue after an RPC disconnect, and the bridge never replays a side-effect request. Old Hosts omit unsupported job tools and parameters; old sidecars retain the original result shape on new Hosts.

</details>
