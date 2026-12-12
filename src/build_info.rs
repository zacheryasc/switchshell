pub const COMMIT: &str = env!("SWITCHSHELL_GIT_COMMIT");
pub const DIRTY: bool = env!("SWITCHSHELL_GIT_DIRTY").as_bytes()[0] == b'1';
pub const VERSION: &str = env!("SWITCHSHELL_VERSION");
