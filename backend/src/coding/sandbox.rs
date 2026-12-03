use std::{
    process::Stdio,
    time::{Duration, Instant},
};

use async_trait::async_trait;
use tokio::{io::AsyncWriteExt, process::Command};
use uuid::Uuid;

use crate::{
    errors::{AppError, AppResult},
    models::CodingLanguage,
};

#[derive(Debug, Clone, Copy)]
pub struct ExecutionLimits {
    pub time_limit_ms: u64,
    pub memory_limit_mb: u64,
}

impl Default for ExecutionLimits {
    fn default() -> Self {
        Self {
            time_limit_ms: 5000,
            memory_limit_mb: 128,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SandboxOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub timed_out: bool,
    pub execution_time_ms: u64,
}

#[async_trait]
pub trait CodeSandbox: Send + Sync {
    async fn execute(
        &self,
        language: CodingLanguage,
        code: &str,
        stdin: &str,
        limits: ExecutionLimits,
    ) -> AppResult<SandboxOutput>;
}

/// Ephemeral Docker-isolated execution sandbox.
/// Never executes untrusted code inside the Rust backend process.
#[derive(Clone, Default)]
pub struct DockerSandbox;

impl DockerSandbox {
    fn image_and_command(language: CodingLanguage) -> (&'static str, &'static str, &'static str) {
        match language {
            CodingLanguage::JavaScript => ("node:22-alpine", "main.js", "node /work/main.js"),
            CodingLanguage::TypeScript => (
                "node:22-alpine",
                "main.ts",
                "node --experimental-strip-types /work/main.ts",
            ),
            CodingLanguage::Python => ("python:3.12-alpine", "main.py", "python3 /work/main.py"),
            CodingLanguage::Rust => (
                "rust:1.85-slim",
                "main.rs",
                "rustc /work/main.rs -O -o /work/main && /work/main",
            ),
        }
    }
}

#[async_trait]
impl CodeSandbox for DockerSandbox {
    async fn execute(
        &self,
        language: CodingLanguage,
        code: &str,
        stdin: &str,
        limits: ExecutionLimits,
    ) -> AppResult<SandboxOutput> {
        let (image, filename, run_cmd) = Self::image_and_command(language);
        let container_name = format!("interviewiq-sbx-{}", Uuid::new_v4());

        let work_dir = std::env::temp_dir().join(&container_name);
        tokio::fs::create_dir_all(&work_dir)
            .await
            .map_err(|e| AppError::Internal(format!("Sandbox temp dir error: {e}")))?;

        let source_path = work_dir.join(filename);
        tokio::fs::write(&source_path, code.as_bytes())
            .await
            .map_err(|e| AppError::Internal(format!("Sandbox source write error: {e}")))?;

        let mem_arg = format!("{}m", limits.memory_limit_mb.clamp(64, 512));
        let mount_arg = format!("{}:/work:rw", work_dir.display());

        let mut cmd = Command::new("docker");
        cmd.args([
            "run",
            "--rm",
            "-i",
            "--name",
            &container_name,
            "--network=none",
            "--read-only",
            "--tmpfs",
            "/tmp:rw,noexec,nosuid,size=32m",
            "--memory",
            &mem_arg,
            "--memory-swap",
            &mem_arg,
            "--cpus=0.5",
            "--pids-limit=64",
            "--cap-drop=ALL",
            "--security-opt=no-new-privileges",
            "-v",
            &mount_arg,
            image,
            "sh",
            "-c",
            run_cmd,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

        let start = Instant::now();
        let mut child = cmd
            .spawn()
            .map_err(|e| AppError::Internal(format!("Failed to start Docker sandbox: {e}")))?;

        if let Some(mut child_stdin) = child.stdin.take() {
            let _ = child_stdin.write_all(stdin.as_bytes()).await;
            let _ = child_stdin.shutdown().await;
        }

        let timeout_ms = limits.time_limit_ms.clamp(500, 15_000);
        let wait_result =
            tokio::time::timeout(Duration::from_millis(timeout_ms), child.wait_with_output()).await;

        let elapsed_ms = start.elapsed().as_millis() as u64;
        let _ = tokio::fs::remove_dir_all(&work_dir).await;

        match wait_result {
            Ok(Ok(output)) => Ok(SandboxOutput {
                stdout: String::from_utf8_lossy(&output.stdout).to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).to_string(),
                exit_code: output.status.code().unwrap_or(-1),
                timed_out: false,
                execution_time_ms: elapsed_ms,
            }),
            Ok(Err(e)) => Err(AppError::Internal(format!("Sandbox wait error: {e}"))),
            Err(_) => {
                // Force-kill timed-out container
                let _ = Command::new("docker")
                    .args(["rm", "-f", &container_name])
                    .output()
                    .await;

                Ok(SandboxOutput {
                    stdout: String::new(),
                    stderr: format!("Time limit exceeded ({timeout_ms}ms)"),
                    exit_code: 124,
                    timed_out: true,
                    execution_time_ms: timeout_ms,
                })
            }
        }
    }
}
