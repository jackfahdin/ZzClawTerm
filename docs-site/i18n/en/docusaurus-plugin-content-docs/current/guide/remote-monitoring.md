# Host monitoring and application FPS

To compare computers, open **Monitoring** on the start page. To inspect one session, open the resource, process or container panel next to its terminal. For ZzClawTerm's own usage, choose **Performance Monitor** on the right.

## Create a dashboard

1. Create a dashboard, name it and select saved SSH hosts. To include the current local terminal, open one in this workspace first.
2. Choose cards or a list and set the sampling interval (1–60 seconds). CPU, memory, disk and network are included. Enable GPU or NPU metrics where useful.
3. Save the dashboard and start monitoring. Wait for the first sample. If one host shows an error, verify that connection, authentication and access to metrics separately. Stop monitoring when finished.

## Performance Monitor

- **MAX FPS** estimates the rate supported by rendering time and the display refresh interval. Right-click to switch to observed FPS. `MAX 60 FPS` does not mean the window redraws 60 times each second. It is separate from remote desktop and Android streaming rates.
- **CPU** measures the application process. One fully used logical core counts as 100%, so the value can exceed 100%.
- **MEM** covers this process only. Windows reports its private committed bytes. Task Manager can show different numbers if it uses whole-machine CPU percentages or private working sets. Separate helper processes are excluded here.

## Panels for the current session

Select an SSH session or a supported local terminal. Use **Settings → Terminal** to configure panel visibility and intervals. Available metrics depend on the host OS, installed tools and account permissions.

| Panel | Setting | Default | Default interval |
|-------|---------|---------|------------------|
| Resource Monitor | Show remote resource info | On | 3 s |
| NVIDIA GPU Monitor | Show NVIDIA GPU Monitor | Off | 3 s |
| Ascend NPU Monitor | Show Ascend NPU Monitor | Off | 3 s |
| Process Manager | Show Process Manager | On | 5 s |
| Containers | Show Containers | On | 10 s |

## Resource Monitor

Open **Resource Monitor** next to the terminal. Remote probes are unavailable in SSH compatibility mode. Standalone SFTP connections have no terminal monitoring.

The panel displays:

- Hostname, OS, architecture, uptime
- Load average
- CPU usage
- Memory usage
- Network throughput

## NVIDIA GPU Monitor

The **NVIDIA GPU Monitor** panel shows NVIDIA GPU status on the remote host. It is off by default; enable **Show NVIDIA GPU Monitor** in **Settings → Terminal**.

The panel displays:

- Driver version and CUDA version
- Summary: GPU count, highest utilization, memory usage, highest temperature
- Per-GPU card: index, model, performance state (pstate), utilization and memory bars; expand for UUID, temperature, power draw, fan speed, and free memory. Utilization above **70% / 90%** is color-coded differently
- A searchable GPU process list (filter by PID, GPU index, user, or process name), sorted by GPU memory used

If the remote host has no NVIDIA GPU or is missing `nvidia-smi`, the panel shows a matching empty state.

## Ascend NPU Monitor

The **Ascend NPU Monitor** panel shows Ascend NPU status on the remote host. It is off by default; enable **Show Ascend NPU Monitor** in **Settings → Terminal**.

The panel displays:

- Driver version and CANN version
- Summary: NPU count, highest AI Core utilization, memory usage, highest temperature
- Per device: device index, Physical ID, Bus ID, AI Core utilization, memory usage, temperature, and power draw
- A searchable NPU compute process list

If the remote host returns no Ascend NPU information, the panel shows a matching empty state.

## Process Manager

The **Process Manager** panel shows a live process list from the remote host. It is **on by default**; turn off **Show Process Manager** in **Settings → Terminal** to hide it.

Key capabilities:

- Total process count and a search box (filter by PID, user, state, command, or full command line)
- Adaptive layout that adds or drops columns based on panel width; sort by process name, PID, CPU%, MEM%, or user
- Expand a process for PID/PPID, user, state, CPU%, memory%, RSS, elapsed time, and the full command line, plus adjusting the nice value (`-20` to `19`) and clicking **Apply** (renice)
- A row action menu to copy the PID or command, or send `TERM` / `HUP` / `STOP` / `CONT` signals; `KILL` first opens a confirmation dialog showing the `kill` command

If the remote host does not support process queries, the panel shows a distinct message.

## Ports and services

In an SSH session or supported local terminal, use **Ports** to filter by port, process or PID. Open **Services** to inspect services on that host. Some details and management actions require elevated privileges. These panels do not currently support local Windows terminals. Supported SSH hosts remain available on Windows.

These panels inspect existing services. To start a temporary file share on this computer, use [Network Tools](./network-tools.md).

## Containers

The **Containers** panel supports Docker and Podman on Linux and macOS local terminals and supported SSH hosts. Choose Auto, Docker or Podman. Auto first tries Docker without elevation, then the current user's Podman. A refresh failure does not silently switch engines. The selection lasts for this host session.

- Check the host, engine, execution identity and version before acting. Use search and the tabs for containers, images, volumes and networks.
- Open a container to inspect its live details. Row actions include logs, shell access, start, stop, restart, kill and remove. Logs and shell access run in the actual terminal.
- With Docker Compose, expand a project to view services and access project or service actions. Podman Compose and pod management are not supported.
- Review the command in the confirmation dialog for destructive actions such as removal, killing a container, Compose down and system prune.

Unavailable metrics are marked accordingly. Switching engine or identity discards the previous environment's data, pending confirmations and late results.
