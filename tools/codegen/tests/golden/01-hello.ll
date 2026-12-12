; junebug llvm ir
; module examples/01-hello/main.jb
; checked int add, sub, mul, and neg use llvm.*.with.overflow.i64 and trap JB5001
; checked int div traps JB5003 on a zero divisor and JB5001 on minimum Int divided by -1, then sdiv
; checked int mod traps JB5003 on a zero divisor, yields 0 for minimum Int modulo -1, then srem
; float ops are ieee binary64 with no fast-math flags
; a nan result is stored as quiet nan 0x7ff8000000000000
target datalayout = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-linux-gnu"

%jb.val = type { i32, i64 }

declare void @jb_rt_print(ptr)
declare void @jb_rt_shutdown()

@c0 = private unnamed_addr constant [13 x i8] c"hello, world\00", align 1
@txt0 = private constant { i64, ptr } { i64 12, ptr @c0 }, align 8

define void @"jb.user.main"(ptr %out, ptr %args, i32 %argc) {
entry:
  %v0 = alloca %jb.val, align 8
  %v1 = alloca %jb.val, align 8
  br label %b0
b0:
  %t0 = ptrtoint ptr @txt0 to i64
  %t1 = insertvalue %jb.val { i32 4, i64 0 }, i64 %t0, 1
  store %jb.val %t1, ptr %v0, align 8
  call void @jb_rt_print(ptr %v0)
  store %jb.val { i32 0, i64 0 }, ptr %v1, align 8
  %t2 = load %jb.val, ptr %v1, align 8
  store %jb.val %t2, ptr %out, align 8
  ret void
}

define i32 @jb_entry() {
entry:
  %out = alloca %jb.val, align 8
  call void @"jb.user.main"(ptr %out, ptr null, i32 0)
  call void @jb_rt_shutdown()
  ret i32 0
}
