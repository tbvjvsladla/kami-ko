//! Concurrent pipe draining and finite process-tree deadlines.
use crate::Result;
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn terminate(child: &mut Child) -> std::io::Result<()> {
    #[cfg(unix)]
    let status = Command::new("kill")
        .args(["-KILL", "--", &format!("-{}", child.id())])
        .status()?;
    #[cfg(windows)]
    let status = Command::new("taskkill.exe")
        .args(["/F", "/T", "/PID", &child.id().to_string()])
        .status()?;
    if !status.success() {
        child.kill()?;
        return Err(std::io::Error::other(
            "자식 트리 정리를 확인하지 못했습니다",
        ));
    }
    Ok(())
}

pub fn call(cmd: &mut Command, input: Option<&str>) -> Result<String> {
    let seconds = cmd
        .get_envs()
        .find(|(key, _)| *key == "KAMI_TIMEOUT_SECONDS")
        .and_then(|(_, value)| value)
        .and_then(|v| v.to_str())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(300);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("stdin pipe 없음")?;
    let mut stdout = child.stdout.take().ok_or("stdout pipe 없음")?;
    let mut stderr = child.stderr.take().ok_or("stderr pipe 없음")?;
    let data = input.unwrap_or_default().as_bytes().to_vec();
    let writer = thread::spawn(move || stdin.write_all(&data));
    let reader = thread::spawn(move || {
        let mut data = Vec::new();
        stdout.read_to_end(&mut data).map(|_| data)
    });
    let errors = thread::spawn(move || {
        let mut data = Vec::new();
        stderr.read_to_end(&mut data).map(|_| data)
    });
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut status = None;
    loop {
        if status.is_none() {
            status = child.try_wait()?;
        }
        if status.is_some() && reader.is_finished() && errors.is_finished() && writer.is_finished()
        {
            break;
        }
        if Instant::now() >= deadline {
            // Never wait indefinitely for a descendant that inherited a pipe.
            let cleanup = terminate(&mut child);
            let _ = child.wait();
            return Err(format!("시간 제한 {seconds}초 초과; 트리 종료 결과: {cleanup:?}").into());
        }
        thread::sleep(Duration::from_millis(15));
    }
    let status = status.ok_or("종료 상태 없음")?;
    let out = reader.join().map_err(|_| "stdout reader 중단")??;
    let err = errors.join().map_err(|_| "stderr reader 중단")??;
    let written = writer.join().map_err(|_| "stdin writer 중단")?;
    if !status.success() {
        return Err(format!(
            "실행 실패 ({status}): {}\n{}",
            String::from_utf8_lossy(&err),
            String::from_utf8_lossy(&out)
        )
        .into());
    }
    written?;
    if !err.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&err));
    }
    Ok(String::from_utf8(out)?)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn drains_both_pipes_and_stdin() -> Result<()> {
        let payload = "x".repeat(1024 * 1024);
        let out = call(
            Command::new("sh").args(["-c", "cat; printf diagnostic >&2"]),
            Some(&payload),
        )?;
        assert_eq!(out, payload);
        Ok(())
    }
    #[test]
    fn timeout_reaps_background_descendants() {
        let started = Instant::now();
        let result = call(
            Command::new("sh")
                .args(["-c", "sleep 30 & wait"])
                .env("KAMI_TIMEOUT_SECONDS", "1"),
            None,
        );
        assert!(result.unwrap_err().to_string().contains("시간 제한"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
    #[test]
    fn nonzero_is_not_success() {
        assert!(
            call(
                Command::new("sh").args(["-c", "echo failure >&2; exit 7"]),
                None
            )
            .is_err()
        );
    }
}
