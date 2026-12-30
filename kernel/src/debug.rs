macro_rules! debug {
    ($($arg:tt)+) => {{
        #[cfg(debug_assertions)]
        $crate::debug::write_line(::core::format_args!($($arg)+));
    }};
}

pub(crate) use debug;

// Only debug when not in release mode
#[cfg(debug_assertions)]
pub(crate) fn write_line(args: core::fmt::Arguments<'_>) {
    use core::fmt::Write as _;

    crate::devices::UART1.direct(|uart| {
        let _ = write!(uart, "{args}\r\n");
    });
}
