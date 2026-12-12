# Emitted Swift ABI bugs

Resolved. `JunebugModule.send` reads a weakly linked `jb_event` (`@_weakLinked`, Darwin symbol `_jb_event`, ELF symbol `jb_event`) and returns when that address is null. A module that does not export `jb_event` links. A module that exports a strong `jb_event` receives `send`. The weak stub object is gone.
