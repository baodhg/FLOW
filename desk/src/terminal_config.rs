use flow_terminal::TerminalConfig;

pub fn described(mut config: TerminalConfig) -> TerminalConfig {
    config = config
        .environment("TERM", "xterm-256color")
        .environment("COLORTERM", "truecolor")
        .environment("TERM_PROGRAM", "FLOW");
    if ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .all(|name| std::env::var_os(name).is_none())
    {
        config = config.environment("LC_CTYPE", "UTF-8");
    }
    config
}
