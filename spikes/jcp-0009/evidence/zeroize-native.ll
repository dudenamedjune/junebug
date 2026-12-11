define dso_local void @jb_drop_plain() unnamed_addr #0 !guid !1921 {
start:
  %_3 = alloca [1 x i8], align 1
  call void @llvm.lifetime.start.p0(ptr nonnull %_3)
  store i8 90, ptr %_3, align 1
  call void asm sideeffect "", "r,~{memory}"(ptr nonnull %_3) #11, !srcloc !548
  call void @llvm.lifetime.end.p0(ptr nonnull %_3)
  ret void
}

define dso_local void @jb_drop_secret() unnamed_addr #0 !guid !1922 {
start:
  %_3 = alloca [1 x i8], align 1
  %secret.sroa.0 = alloca i8, align 1
  %secret.sroa.5 = alloca i8, align 1
  %secret.sroa.6 = alloca i8, align 1
  %secret.sroa.7 = alloca i8, align 1
  %secret.sroa.8 = alloca i8, align 1
  %secret.sroa.9 = alloca i8, align 1
  %secret.sroa.10 = alloca i8, align 1
  %secret.sroa.11 = alloca i8, align 1
  %secret.sroa.12 = alloca i8, align 1
  %secret.sroa.13 = alloca i8, align 1
  %secret.sroa.14 = alloca i8, align 1
  %secret.sroa.15 = alloca i8, align 1
  %secret.sroa.16 = alloca i8, align 1
  %secret.sroa.17 = alloca i8, align 1
  %secret.sroa.18 = alloca i8, align 1
  %secret.sroa.19 = alloca i8, align 1
  %secret.sroa.20 = alloca i8, align 1
  %secret.sroa.21 = alloca i8, align 1
  %secret.sroa.22 = alloca i8, align 1
  %secret.sroa.23 = alloca i8, align 1
  %secret.sroa.24 = alloca i8, align 1
  %secret.sroa.25 = alloca i8, align 1
  %secret.sroa.26 = alloca i8, align 1
  %secret.sroa.27 = alloca i8, align 1
  %secret.sroa.28 = alloca i8, align 1
  %secret.sroa.29 = alloca i8, align 1
  %secret.sroa.30 = alloca i8, align 1
  %secret.sroa.31 = alloca i8, align 1
  %secret.sroa.32 = alloca i8, align 1
  %secret.sroa.33 = alloca i8, align 1
  %secret.sroa.34 = alloca i8, align 1
  %secret.sroa.35 = alloca i8, align 1
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.0)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.5)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.6)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.7)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.8)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.9)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.10)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.11)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.12)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.13)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.14)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.15)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.16)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.17)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.18)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.19)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.20)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.21)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.22)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.23)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.24)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.25)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.26)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.27)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.28)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.29)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.30)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.31)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.32)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.33)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.34)
  call void @llvm.lifetime.start.p0(ptr nonnull %secret.sroa.35)
  call void @llvm.lifetime.start.p0(ptr nonnull %_3)
  store i8 90, ptr %_3, align 1
  call void asm sideeffect "", "r,~{memory}"(ptr nonnull %_3) #11, !srcloc !548
  call void @llvm.lifetime.end.p0(ptr nonnull %_3)
  store volatile i8 0, ptr %secret.sroa.0, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.5, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.6, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.7, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.8, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.9, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.10, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.11, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.12, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.13, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.14, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.15, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.16, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.17, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.18, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.19, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.20, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.21, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.22, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.23, align 1, !alias.scope !1923, !noalias !1930
; ...
  store volatile i8 0, ptr %secret.sroa.24, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.25, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.26, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.27, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.28, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.29, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.30, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.31, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.32, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.33, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.34, align 1, !alias.scope !1923, !noalias !1930
  store volatile i8 0, ptr %secret.sroa.35, align 1, !alias.scope !1923, !noalias !1930
}

define dso_local void @jb_wipe_plain(ptr nofree noundef writeonly captures(none) %buf, i64 noundef %n) unnamed_addr #9 !guid !1933 {
start:
  call void @llvm.assume(i1 true) [ "nonnull"(ptr %buf) ]
  %_171 = icmp samesign eq i64 %n, 0
  br i1 %_171, label %bb2, label %bb3.preheader

bb3.preheader:                                    ; preds = %start
  tail call void @llvm.memset.p0.i64(ptr nonnull align 1 %buf, i8 0, i64 %n, i1 false)
  br label %bb2

bb2:                                              ; preds = %bb3.preheader, %start
  ret void
}

define dso_local void @jb_wipe_zeroize(ptr noundef %buf, i64 noundef %n) unnamed_addr #10 !guid !1934 {
start:
  tail call void @llvm.memset.p0.i64(ptr nonnull align 1 %buf, i8 0, i64 range(i64 0, -9223372036854775808) %n, i1 false), !alias.scope !1935
  tail call void asm sideeffect inteldialect "# ${0:q}", "r,~{memory}"(ptr nonnull %buf) #28, !srcloc !1940
  ret void
}
