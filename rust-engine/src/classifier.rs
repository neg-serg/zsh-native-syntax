/// Command type codes matching ZNSYN_CMD_* constants in ffi.h.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CommandType {
    Unknown = 0,
    Builtin = 1,
    External = 2,
    Function = 3,
    Alias = 4,
    Reserved = 5,
    Precommand = 6,
    Hashed = 7,
}

/// Function pointer types matching the C callback typedefs.
pub type CommandClassifierFn = unsafe extern "C" fn(*const u8, usize) -> u8;
pub type PathCheckerFn = unsafe extern "C" fn(*const u8, usize) -> u8;

/// Wraps the C callback function pointers with safe Rust interfaces.
pub struct CommandClassifier {
    classifier: CommandClassifierFn,
    path_checker: PathCheckerFn,
}

impl CommandClassifier {
    pub fn new(classifier: CommandClassifierFn, path_checker: PathCheckerFn) -> Self {
        CommandClassifier {
            classifier,
            path_checker,
        }
    }

    /// Classify a command word. Returns the command type.
    /// The name is a byte slice (not null-terminated).
    pub fn classify_command(&self, name: &[u8]) -> CommandType {
        if name.is_empty() {
            return CommandType::Unknown;
        }
        let code = unsafe { (self.classifier)(name.as_ptr(), name.len()) };
        match code {
            1 => CommandType::Builtin,
            2 => CommandType::External,
            3 => CommandType::Function,
            4 => CommandType::Alias,
            5 => CommandType::Reserved,
            6 => CommandType::Precommand,
            7 => CommandType::Hashed,
            _ => CommandType::Unknown,
        }
    }

    /// Check if a path exists on the filesystem.
    pub fn path_exists(&self, path: &[u8]) -> bool {
        if path.is_empty() {
            return false;
        }
        let result = unsafe { (self.path_checker)(path.as_ptr(), path.len()) };
        result != 0
    }

    /// Check path type: 0 = not found, 1 = file, 2 = directory.
    pub fn path_type(&self, path: &[u8]) -> u8 {
        if path.is_empty() {
            return 0;
        }
        unsafe { (self.path_checker)(path.as_ptr(), path.len()) }
    }
}

/// Zsh reserved words — used for local classification when the C callback
/// is not available (e.g., in unit tests) or for pre-filtering.
pub static RESERVED_WORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi",
    "for", "in", "do", "done",
    "while", "until", "repeat",
    "case", "esac",
    "select",
    "function",
    "time", "coproc", "nocorrect",
    "foreach", "end",
    "{", "}",
    "!", "[[", "]]",
];

/// Precommand modifiers — commands that take another command as argument.
pub static PRECOMMAND_WORDS: &[&str] = &[
    "builtin", "command", "exec", "noglob", "nocorrect",
    "pkexec", "sudo", "doas",
];

/// Check if a word is a known reserved word (local check, no callback).
pub fn is_reserved_word(word: &[u8]) -> bool {
    if let Ok(s) = std::str::from_utf8(word) {
        RESERVED_WORDS.iter().any(|&rw| rw == s)
    } else {
        false
    }
}

/// Check if a word is a precommand modifier.
pub fn is_precommand(word: &[u8]) -> bool {
    if let Ok(s) = std::str::from_utf8(word) {
        PRECOMMAND_WORDS.iter().any(|&pc| pc == s)
    } else {
        false
    }
}

/// A mock classifier for testing (doesn't call into C).
#[cfg(test)]
pub fn mock_classifier() -> CommandClassifier {
    unsafe extern "C" fn mock_classify(name: *const u8, len: usize) -> u8 {
        let slice = std::slice::from_raw_parts(name, len);
        if let Ok(s) = std::str::from_utf8(slice) {
            // Simulate some well-known commands
            match s {
                "ls" | "cat" | "grep" | "echo" | "date" | "whoami" | "rm" | "cp" | "mv"
                | "mkdir" | "touch" | "find" | "sed" | "awk" | "sort" | "head" | "tail"
                | "wc" | "tr" | "cut" | "tee" | "xargs" | "man" => 2, // External
                "cd" | "pushd" | "popd" | "export" | "unset" | "typeset" | "local"
                | "declare" | "readonly" | "shift" | "return" | "exit" | "source"
                | "eval" | "set" | "unsetopt" | "setopt" | "autoload" | "zmodload"
                | "hash" | "alias" | "unalias" | "bg" | "fg" | "jobs" | "wait"
                | "kill" | "trap" | "umask" | "ulimit" | "getopts" | "read"
                | "print" | "printf" | "break" | "continue" | "true" | "false"
                | "test" | "emulate" | "whence" | "where" | "which" | "type" => 1, // Builtin
                "if" | "then" | "else" | "elif" | "fi" | "for" | "in" | "do" | "done"
                | "while" | "until" | "repeat" | "case" | "esac" | "select" | "function"
                | "time" | "coproc" | "foreach" | "end" => 5, // Reserved
                "builtin" | "command" | "exec" | "noglob" | "nocorrect" => 6, // Precommand
                _ => 0, // Unknown
            }
        } else {
            0
        }
    }

    unsafe extern "C" fn mock_path_check(path: *const u8, len: usize) -> u8 {
        let slice = std::slice::from_raw_parts(path, len);
        if let Ok(s) = std::str::from_utf8(slice) {
            // Simulate: /tmp and /usr are directories, /usr/bin/ls is a file
            match s {
                "/" | "/tmp" | "/usr" | "/usr/local" | "/usr/local/bin" => 2, // directory
                _ if s.starts_with("/tmp/") || s.starts_with("/usr/") => {
                    // Files under known dirs
                    if s.ends_with('/') { 2 } else { 1 }
                }
                _ => 0,
            }
        } else {
            0
        }
    }

    CommandClassifier::new(mock_classify, mock_path_check)
}
