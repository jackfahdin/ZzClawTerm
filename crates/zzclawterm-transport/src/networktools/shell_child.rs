//! 负责回收本地 Shell 子进程的阻塞所有者。
//!
//! 异步 Shell 启动或桥接任务可能在第一次轮询前被取消，因此子进程不能
//! 只依赖异步任务的 Drop 来回收。这里把子进程交给独立的阻塞线程，线程
//! 持续轮询退出状态，并在接收端被丢弃后主动终止子进程。

use portable_pty::{Child, WriteCancellation};
use std::time::Duration;
use tokio::sync::oneshot;

pub(super) struct ShellChild {
    pub(super) status: oneshot::Receiver<u32>,
    cancellation: WriteCancellation,
}

impl ShellChild {
    pub(super) fn new(
        mut child: Box<dyn Child + Send + Sync>,
        cancellation: WriteCancellation,
    ) -> Self {
        let (tx, status) = oneshot::channel();
        tokio::task::spawn_blocking(move || {
            loop {
                match child.try_wait() {
                    Ok(Some(exit)) => {
                        let _ = tx.send(exit.exit_code());
                        return;
                    }
                    Ok(None) if !tx.is_closed() => std::thread::sleep(Duration::from_millis(50)),
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return;
                    }
                }
            }
        });
        Self {
            status,
            cancellation,
        }
    }
}

impl Drop for ShellChild {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}
