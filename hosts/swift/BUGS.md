# Emitted Swift ABI bugs

Resolved. Optional exports (`jb_event`, `jb_event_buf_ptr`, `jb_event_buf_cap`) are weakly linked (`@_weakLinked`; Darwin names carry a leading underscore, ELF names do not). `JunebugModule.send` returns when the `jb_event` address is null. A module that does not export those symbols links. A module that exports a strong `jb_event` receives `send`. The weak stub object is gone.
