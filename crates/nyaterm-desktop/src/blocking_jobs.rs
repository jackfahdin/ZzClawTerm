//! Compatibility facade; execution is owned by zzclawterm-executor.

pub use zzclawterm_executor::blocking::{
    BlockingJobScheduler, CancellationToken, JobCancellationHandle, JobExecutionError, JobFailure,
    JobHandle, JobOutcome, JobRejected, JobTask, SchedulerMetrics, SchedulerStartError,
};
