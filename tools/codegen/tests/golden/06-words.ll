; junebug llvm ir
; module examples/06-words/main.jb
; checked int add, sub, mul, and neg use llvm.*.with.overflow.i64 and trap JB5001
; checked int div traps JB5003 on a zero divisor and JB5001 on minimum Int divided by -1, then sdiv
; checked int mod traps JB5003 on a zero divisor, yields 0 for minimum Int modulo -1, then srem
; float ops are ieee binary64 with no fast-math flags
; a nan result is stored as quiet nan 0x7ff8000000000000
target datalayout = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-pc-linux-gnu"

%jb.val = type { i32, i64 }

declare void @jb_rt_panic(i32, ptr, i32, i32) noreturn
declare void @jb_rt_print(ptr)
declare void @jb_rt_show(ptr, ptr)
declare void @jb_rt_text_concat(ptr, ptr, ptr)
declare void @jb_rt_text_words(ptr, ptr)
declare void @jb_rt_list_join(ptr, ptr, ptr)
declare void @jb_rt_list_reduce(ptr, ptr, ptr, ptr)
declare void @jb_rt_list_filter(ptr, ptr, ptr)
declare void @jb_rt_list_map(ptr, ptr, ptr)
declare void @jb_rt_list_sorted_by(ptr, ptr, ptr)
declare void @jb_rt_map_empty(ptr)
declare void @jb_rt_map_set(ptr, ptr, ptr, ptr)
declare void @jb_rt_map_get(ptr, ptr, ptr)
declare void @jb_rt_map_entries(ptr, ptr)
declare void @jb_rt_map_len(ptr, ptr)
declare void @jb_rt_record_new(ptr, i32, ptr)
declare void @jb_rt_field_get(ptr, ptr, i32)
declare void @jb_rt_shutdown()
declare void @jb_rt_or_is_success(ptr, ptr)
declare void @jb_rt_or_success_value(ptr, ptr)
declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64)
declare { i64, i1 } @llvm.ssub.with.overflow.i64(i64, i64)

@c0 = private unnamed_addr constant [26 x i8] c"examples/06-words/main.jb\00", align 1
@c1 = private unnamed_addr constant [3 x i8] c" x\00", align 1
@c2 = private unnamed_addr constant [32 x i8] c"the cat and the hat and the bat\00", align 1
@c3 = private unnamed_addr constant [16 x i8] c" distinct words\00", align 1
@c4 = private unnamed_addr constant [3 x i8] c", \00", align 1
@txt0 = private constant { i64, ptr } { i64 2, ptr @c1 }, align 8
@txt1 = private constant { i64, ptr } { i64 31, ptr @c2 }, align 8
@txt2 = private constant { i64, ptr } { i64 15, ptr @c3 }, align 8
@txt3 = private constant { i64, ptr } { i64 2, ptr @c4 }, align 8

define void @"jb.user.main.lam0"(ptr %out, ptr %args, i32 %argc) {
entry:
  %v0 = alloca %jb.val, align 8
  %v1 = alloca %jb.val, align 8
  %v2 = alloca %jb.val, align 8
  %v3 = alloca %jb.val, align 8
  %v4 = alloca %jb.val, align 8
  %v5 = alloca %jb.val, align 8
  %v6 = alloca %jb.val, align 8
  %v7 = alloca %jb.val, align 8
  %v8 = alloca %jb.val, align 8
  %v9 = alloca %jb.val, align 8
  %t0 = getelementptr inbounds %jb.val, ptr %args, i64 0
  %t1 = load %jb.val, ptr %t0, align 8
  store %jb.val %t1, ptr %v0, align 8
  %t2 = getelementptr inbounds %jb.val, ptr %args, i64 1
  %t3 = load %jb.val, ptr %t2, align 8
  store %jb.val %t3, ptr %v1, align 8
  br label %b0
b0:
  call void @jb_rt_map_get(ptr %v2, ptr %v0, ptr %v1)
  call void @jb_rt_or_is_success(ptr %v4, ptr %v2)
  %t4 = load %jb.val, ptr %v4, align 8
  %t5 = extractvalue %jb.val %t4, 1
  %t6 = icmp ne i64 %t5, 0
  br i1 %t6, label %b2, label %b3
b1:
  %t7 = insertvalue %jb.val { i32 1, i64 0 }, i64 1, 1
  store %jb.val %t7, ptr %v7, align 8
  %t8 = load %jb.val, ptr %v3, align 8
  %t9 = load %jb.val, ptr %v7, align 8
  %t10 = extractvalue %jb.val %t8, 1
  %t11 = extractvalue %jb.val %t9, 1
  %t12 = call { i64, i1 } @llvm.sadd.with.overflow.i64(i64 %t10, i64 %t11)
  %t13 = extractvalue { i64, i1 } %t12, 0
  %t14 = extractvalue { i64, i1 } %t12, 1
  br i1 %t14, label %ov.0, label %ok.1
ov.0:
  call void @jb_rt_panic(i32 5001, ptr @c0, i32 4, i32 106)
  unreachable
ok.1:
  %t15 = insertvalue %jb.val { i32 1, i64 0 }, i64 %t13, 1
  store %jb.val %t15, ptr %v8, align 8
  call void @jb_rt_map_set(ptr %v9, ptr %v0, ptr %v1, ptr %v8)
  %t16 = load %jb.val, ptr %v9, align 8
  store %jb.val %t16, ptr %out, align 8
  ret void
b2:
  call void @jb_rt_or_success_value(ptr %v5, ptr %v2)
  %t17 = load %jb.val, ptr %v5, align 8
  store %jb.val %t17, ptr %v3, align 8
  br label %b1
b3:
  %t18 = insertvalue %jb.val { i32 1, i64 0 }, i64 0, 1
  store %jb.val %t18, ptr %v6, align 8
  %t19 = load %jb.val, ptr %v6, align 8
  store %jb.val %t19, ptr %v3, align 8
  br label %b1
}

define void @"jb.user.main.lam1"(ptr %out, ptr %args, i32 %argc) {
entry:
  %v0 = alloca %jb.val, align 8
  %v1 = alloca %jb.val, align 8
  %v2 = alloca %jb.val, align 8
  %v3 = alloca %jb.val, align 8
  %t0 = getelementptr inbounds %jb.val, ptr %args, i64 0
  %t1 = load %jb.val, ptr %t0, align 8
  store %jb.val %t1, ptr %v0, align 8
  br label %b0
b0:
  call void @jb_rt_field_get(ptr %v1, ptr %v0, i32 1)
  %t2 = insertvalue %jb.val { i32 1, i64 0 }, i64 1, 1
  store %jb.val %t2, ptr %v2, align 8
  %t3 = load %jb.val, ptr %v1, align 8
  %t4 = load %jb.val, ptr %v2, align 8
  %t5 = extractvalue %jb.val %t3, 1
  %t6 = extractvalue %jb.val %t4, 1
  %t7 = icmp sgt i64 %t5, %t6
  %t8 = zext i1 %t7 to i64
  %t9 = insertvalue %jb.val { i32 3, i64 0 }, i64 %t8, 1
  store %jb.val %t9, ptr %v3, align 8
  %t10 = load %jb.val, ptr %v3, align 8
  store %jb.val %t10, ptr %out, align 8
  ret void
}

define void @"jb.user.main.lam2"(ptr %out, ptr %args, i32 %argc) {
entry:
  %v0 = alloca %jb.val, align 8
  %v1 = alloca %jb.val, align 8
  %v2 = alloca %jb.val, align 8
  %t0 = getelementptr inbounds %jb.val, ptr %args, i64 0
  %t1 = load %jb.val, ptr %t0, align 8
  store %jb.val %t1, ptr %v0, align 8
  br label %b0
b0:
  call void @jb_rt_field_get(ptr %v1, ptr %v0, i32 1)
  %t2 = load %jb.val, ptr %v1, align 8
  %t3 = extractvalue %jb.val %t2, 1
  %t4 = call { i64, i1 } @llvm.ssub.with.overflow.i64(i64 0, i64 %t3)
  %t5 = extractvalue { i64, i1 } %t4, 0
  %t6 = extractvalue { i64, i1 } %t4, 1
  br i1 %t6, label %ov.0, label %ok.1
ov.0:
  call void @jb_rt_panic(i32 5001, ptr @c0, i32 5, i32 24)
  unreachable
ok.1:
  %t7 = insertvalue %jb.val { i32 1, i64 0 }, i64 %t5, 1
  store %jb.val %t7, ptr %v2, align 8
  %t8 = load %jb.val, ptr %v2, align 8
  store %jb.val %t8, ptr %out, align 8
  ret void
}

define void @"jb.user.main.lam3"(ptr %out, ptr %args, i32 %argc) {
entry:
  %v0 = alloca %jb.val, align 8
  %v1 = alloca %jb.val, align 8
  %v2 = alloca %jb.val, align 8
  %v3 = alloca %jb.val, align 8
  %v4 = alloca %jb.val, align 8
  %v5 = alloca %jb.val, align 8
  %v6 = alloca %jb.val, align 8
  %t0 = getelementptr inbounds %jb.val, ptr %args, i64 0
  %t1 = load %jb.val, ptr %t0, align 8
  store %jb.val %t1, ptr %v0, align 8
  br label %b0
b0:
  call void @jb_rt_field_get(ptr %v1, ptr %v0, i32 0)
  %t2 = ptrtoint ptr @txt0 to i64
  %t3 = insertvalue %jb.val { i32 4, i64 0 }, i64 %t2, 1
  store %jb.val %t3, ptr %v2, align 8
  call void @jb_rt_text_concat(ptr %v3, ptr %v1, ptr %v2)
  call void @jb_rt_field_get(ptr %v4, ptr %v0, i32 1)
  call void @jb_rt_show(ptr %v5, ptr %v4)
  call void @jb_rt_text_concat(ptr %v6, ptr %v3, ptr %v5)
  %t4 = load %jb.val, ptr %v6, align 8
  store %jb.val %t4, ptr %out, align 8
  ret void
}

define void @"jb.user.main"(ptr %out, ptr %args, i32 %argc) {
entry:
  %v0 = alloca %jb.val, align 8
  %v1 = alloca %jb.val, align 8
  %v2 = alloca %jb.val, align 8
  %v3 = alloca %jb.val, align 8
  %v4 = alloca %jb.val, align 8
  %v5 = alloca %jb.val, align 8
  %v6 = alloca %jb.val, align 8
  %v7 = alloca %jb.val, align 8
  %v8 = alloca %jb.val, align 8
  %v9 = alloca %jb.val, align 8
  %v10 = alloca %jb.val, align 8
  %v11 = alloca %jb.val, align 8
  %v12 = alloca %jb.val, align 8
  %v13 = alloca %jb.val, align 8
  %v14 = alloca %jb.val, align 8
  %v15 = alloca %jb.val, align 8
  %v16 = alloca %jb.val, align 8
  %v17 = alloca %jb.val, align 8
  %v18 = alloca %jb.val, align 8
  %v19 = alloca %jb.val, align 8
  br label %b0
b0:
  %t0 = ptrtoint ptr @txt1 to i64
  %t1 = insertvalue %jb.val { i32 4, i64 0 }, i64 %t0, 1
  store %jb.val %t1, ptr %v0, align 8
  call void @jb_rt_text_words(ptr %v1, ptr %v0)
  call void @jb_rt_map_empty(ptr %v2)
  %t2 = ptrtoint ptr @"jb.user.main.lam0" to i64
  %t3 = insertvalue %jb.val { i32 10, i64 0 }, i64 %t2, 1
  store %jb.val %t3, ptr %v3, align 8
  call void @jb_rt_list_reduce(ptr %v4, ptr %v1, ptr %v2, ptr %v3)
  call void @jb_rt_map_entries(ptr %v5, ptr %v4)
  %t4 = ptrtoint ptr @"jb.user.main.lam1" to i64
  %t5 = insertvalue %jb.val { i32 10, i64 0 }, i64 %t4, 1
  store %jb.val %t5, ptr %v6, align 8
  call void @jb_rt_list_filter(ptr %v7, ptr %v5, ptr %v6)
  %t6 = ptrtoint ptr @"jb.user.main.lam2" to i64
  %t7 = insertvalue %jb.val { i32 10, i64 0 }, i64 %t6, 1
  store %jb.val %t7, ptr %v8, align 8
  call void @jb_rt_list_sorted_by(ptr %v9, ptr %v7, ptr %v8)
  %t8 = ptrtoint ptr @"jb.user.main.lam3" to i64
  %t9 = insertvalue %jb.val { i32 10, i64 0 }, i64 %t8, 1
  store %jb.val %t9, ptr %v10, align 8
  call void @jb_rt_list_map(ptr %v11, ptr %v9, ptr %v10)
  call void @jb_rt_map_len(ptr %v12, ptr %v4)
  call void @jb_rt_show(ptr %v13, ptr %v12)
  %t10 = ptrtoint ptr @txt2 to i64
  %t11 = insertvalue %jb.val { i32 4, i64 0 }, i64 %t10, 1
  store %jb.val %t11, ptr %v14, align 8
  call void @jb_rt_text_concat(ptr %v15, ptr %v13, ptr %v14)
  call void @jb_rt_print(ptr %v15)
  store %jb.val { i32 0, i64 0 }, ptr %v16, align 8
  %t12 = ptrtoint ptr @txt3 to i64
  %t13 = insertvalue %jb.val { i32 4, i64 0 }, i64 %t12, 1
  store %jb.val %t13, ptr %v17, align 8
  call void @jb_rt_list_join(ptr %v18, ptr %v11, ptr %v17)
  call void @jb_rt_print(ptr %v18)
  store %jb.val { i32 0, i64 0 }, ptr %v19, align 8
  %t14 = load %jb.val, ptr %v19, align 8
  store %jb.val %t14, ptr %out, align 8
  ret void
}

define i32 @jb_entry() {
entry:
  %out = alloca %jb.val, align 8
  call void @"jb.user.main"(ptr %out, ptr null, i32 0)
  call void @jb_rt_shutdown()
  ret i32 0
}
