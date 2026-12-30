use std::process::Command;

/// Cargo's target runner launches the harness. Under QEMU, each child
/// process running the target binary also needs an explicit runner.
pub(crate) fn stuff_command() -> Command {
    let binary = env!("CARGO_BIN_EXE_stuff");
    if let Some(runner) = std::env::var_os("STUFF_TEST_RUNNER") {
        let mut command = Command::new(runner);
        command.arg(binary).env_remove("STUFF_TEST_RUNNER");
        command
    } else {
        Command::new(binary)
    }
}
