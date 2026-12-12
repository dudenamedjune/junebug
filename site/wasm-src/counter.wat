(module
  ;; Host writes a little-endian i32 step at address 128, then calls jb_event.
  (import "jb" "jb_print" (func $print (param i32 i32)))
  (import "jb" "jb_panic" (func $panic (param i32 i32)))
  (memory (export "memory") 1)
  (global $count (mut i32) (i32.const 0))
  (func $print_count
    (local $n i32)
    (local $cursor i32)
    (local $negative i32)
    (local.set $n (global.get $count))
    (i32.store8 (i32.const 95) (i32.const 10))
    (local.set $cursor (i32.const 95))
    (if (i32.lt_s (local.get $n) (i32.const 0))
      (then
        (local.set $negative (i32.const 1))
        (local.set $n (i32.sub (i32.const 0) (local.get $n)))))
    (loop $digits
      (local.set $cursor (i32.sub (local.get $cursor) (i32.const 1)))
      (i32.store8
        (local.get $cursor)
        (i32.add (i32.const 48) (i32.rem_u (local.get $n) (i32.const 10))))
      (local.set $n (i32.div_u (local.get $n) (i32.const 10)))
      (br_if $digits (i32.ne (local.get $n) (i32.const 0))))
    (if (i32.eq (local.get $negative) (i32.const 1))
      (then
        (local.set $cursor (i32.sub (local.get $cursor) (i32.const 1)))
        (i32.store8 (local.get $cursor) (i32.const 45))))
    (call $print
      (local.get $cursor)
      (i32.sub (i32.const 96) (local.get $cursor))))
  (func (export "jb_entry") (result i32)
    (call $print_count)
    (i32.const 0))
  (func (export "jb_event") (param $ptr i32) (param $len i32)
    (global.set $count
      (i32.add (global.get $count) (i32.load (local.get $ptr))))
    (call $print_count))
  (func (export "jb_fail_ptr") (result i32)
    (i32.const 0))
  (func (export "jb_fail_len") (result i32)
    (i32.const 0))
  (func (export "jb_halt_code_get") (result i32)
    (i32.const 0)))
