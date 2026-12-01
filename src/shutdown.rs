use std::{
    env, io,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub deadline: u64,
    pub duration: u32,
}

impl Schedule {
    pub fn remaining_duration(self, now: SystemTime) -> Duration {
        let end = UNIX_EPOCH + Duration::from_secs(self.deadline);
        end.duration_since(now).unwrap_or_default()
    }

    pub fn remaining(self, now: SystemTime) -> u64 {
        let left = self.remaining_duration(now);
        left.as_secs() + u64::from(left.subsec_nanos() != 0)
    }
}

#[derive(Clone, Copy)]
pub enum Operation {
    Read,
    Start(u32),
    Cancel(u64),
}

impl Operation {
    pub fn run(self) -> io::Result<Option<Schedule>> {
        let windows =
            env::var_os("SystemRoot").ok_or_else(|| io::Error::other("Falta SystemRoot"))?;
        let powershell =
            PathBuf::from(windows).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let mut command = Command::new(powershell);
        let operation = match self {
            Self::Read => "read",
            Self::Start(seconds) => {
                command.env("SLEEPYTIMER_SECONDS", seconds.to_string());
                "start"
            }
            Self::Cancel(deadline) => {
                command.env("SLEEPYTIMER_DEADLINE", deadline.to_string());
                "cancel"
            }
        };
        let output = command
            .env("SLEEPYTIMER_OPERATION", operation)
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                include_str!("shutdown.ps1"),
            ])
            .creation_flags(0x08000000)
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other(
                "El Programador de tareas de Windows rechazó la operación.",
            ));
        }
        parse_schedule(&String::from_utf8_lossy(&output.stdout))
    }
}

fn parse_schedule(output: &str) -> io::Result<Option<Schedule>> {
    let mut fields = output.split_whitespace();
    let deadline = fields.next().and_then(|field| field.parse::<u64>().ok());
    let duration = fields.next().and_then(|field| field.parse::<u32>().ok());
    match (deadline, duration, fields.next()) {
        (Some(0), Some(0), None) => Ok(None),
        (Some(deadline @ 1..=253_402_300_799), Some(duration @ 1..=359_940), None) => {
            Ok(Some(Schedule { deadline, duration }))
        }
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Windows devolvió un plazo inválido.",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_the_remaining_time_from_windows() {
        let schedule = parse_schedule("1000 60\r\n").unwrap().unwrap();
        assert_eq!(schedule.duration, 60);
        assert_eq!(
            schedule.remaining_duration(UNIX_EPOCH + Duration::from_millis(999_900)),
            Duration::from_millis(100)
        );
        assert_eq!(
            schedule.remaining(UNIX_EPOCH + Duration::from_millis(999_900)),
            1
        );
        assert_eq!(
            schedule.remaining(UNIX_EPOCH + Duration::from_secs(1000)),
            0
        );
        assert_eq!(
            schedule.remaining(UNIX_EPOCH + Duration::from_secs(1100)),
            0
        );
    }

    #[test]
    fn rejects_invalid_schedules() {
        assert_eq!(parse_schedule("0 0").unwrap(), None);
        assert!(parse_schedule("1000 0").is_err());
        assert!(parse_schedule("1000 60 extra").is_err());
    }
}
