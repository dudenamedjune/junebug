define dso_local void @jb_drop_plain() unnamed_addr #0 !guid !130 {
start:
  %_3 = alloca [1 x i8], align 1
  call void @llvm.lifetime.start.p0(ptr nonnull %_3)
  store i8 90, ptr %_3, align 1
  call void asm sideeffect "", "r,~{memory}"(ptr nonnull %_3) #13, !srcloc !8
  call void @llvm.lifetime.end.p0(ptr nonnull %_3)
  ret void
}

define dso_local void @jb_drop_secret() unnamed_addr #0 !guid !131 {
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
  call void asm sideeffect "", "r,~{memory}"(ptr nonnull %_3) #13, !srcloc !8
  call void @llvm.lifetime.end.p0(ptr nonnull %_3)
  store volatile i8 0, ptr %secret.sroa.0, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.5, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.6, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.7, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.8, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.9, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.10, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.11, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.12, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.13, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.14, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.15, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.16, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.17, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.18, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.19, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.20, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.21, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.22, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.23, align 1, !alias.scope !132, !noalias !139
; ...
  store volatile i8 0, ptr %secret.sroa.24, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.25, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.26, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.27, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.28, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.29, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.30, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.31, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.32, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.33, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.34, align 1, !alias.scope !132, !noalias !139
  store volatile i8 0, ptr %secret.sroa.35, align 1, !alias.scope !132, !noalias !139
}

define dso_local void @jb_wipe_plain(ptr nofree noundef writeonly captures(none) %buf, i32 noundef %n) unnamed_addr #3 !guid !142 {
start:
  call void @llvm.assume(i1 true) [ "nonnull"(ptr %buf) ]
  %_171 = icmp samesign eq i32 %n, 0
  br i1 %_171, label %bb2, label %bb3.preheader

bb3.preheader:                                    ; preds = %start
  tail call void @llvm.memset.p0.i32(ptr nonnull align 1 %buf, i8 0, i32 %n, i1 false)
  br label %bb2

bb2:                                              ; preds = %bb3.preheader, %start
  ret void
}

define dso_local void @jb_wipe_zeroize(ptr nofree noundef captures(address) %buf, i32 noundef %n) unnamed_addr #4 !guid !143 {
start:
  %_6.i.i = alloca [16 x i8], align 1
  tail call void @llvm.experimental.noalias.scope.decl(metadata !144)
  %len_rounded_down.i.i = and i32 %n, 2147483632
  %_24.i1.i = getelementptr inbounds nuw i8, ptr %buf, i32 %len_rounded_down.i.i
  %_25.i.i = and i32 %n, 15
  %0 = icmp samesign ult i32 %n, 16
  br i1 %0, label %bb3.i.i, label %bb2.i.i

bb3.i.i:                                          ; preds = %bb14.i.i, %start
  %1 = getelementptr inbounds nuw i8, ptr %_24.i1.i, i32 %_25.i.i
  %_39.i4.i = icmp samesign eq i32 %_25.i.i, 0
  br i1 %_39.i4.i, label %_RNvXs9_CsfwJAwFgcUpO_7zeroizeShNtB5_7Zeroize7zeroizeCs1IogxZZDyKd_4leak.exit, label %bb25.i.i.preheader

bb25.i.i.preheader:                               ; preds = %bb3.i.i
  %xtraiter1 = and i32 %n, 7
  %lcmp.mod2.not = icmp eq i32 %xtraiter1, 0
  br i1 %lcmp.mod2.not, label %bb25.i.i.prol.loopexit, label %bb25.i.i.prol

bb25.i.i.prol:                                    ; preds = %bb25.i.i.preheader, %bb25.i.i.prol
  %_41.sroa.0.0.i5.i.prol = phi ptr [ %_45.i.i.prol, %bb25.i.i.prol ], [ %_24.i1.i, %bb25.i.i.preheader ]
  %prol.iter3 = phi i32 [ %prol.iter3.next, %bb25.i.i.prol ], [ 0, %bb25.i.i.preheader ]
  %_45.i.i.prol = getelementptr inbounds nuw i8, ptr %_41.sroa.0.0.i5.i.prol, i32 1
  store volatile i8 0, ptr %_41.sroa.0.0.i5.i.prol, align 1, !alias.scope !144
  %prol.iter3.next = add i32 %prol.iter3, 1
  %prol.iter3.cmp.not = icmp eq i32 %prol.iter3.next, %xtraiter1
  br i1 %prol.iter3.cmp.not, label %bb25.i.i.prol.loopexit, label %bb25.i.i.prol, !llvm.loop !147

bb25.i.i.prol.loopexit:                           ; preds = %bb25.i.i.prol, %bb25.i.i.preheader
  %_41.sroa.0.0.i5.i.unr = phi ptr [ %_24.i1.i, %bb25.i.i.preheader ], [ %_45.i.i.prol, %bb25.i.i.prol ]
  %2 = icmp samesign ult i32 %_25.i.i, 8
  br i1 %2, label %_RNvXs9_CsfwJAwFgcUpO_7zeroizeShNtB5_7Zeroize7zeroizeCs1IogxZZDyKd_4leak.exit, label %bb25.i.i

bb2.i.i:                                          ; preds = %start
  call void @llvm.lifetime.start.p0(ptr nonnull %_6.i.i)
  call void @llvm.memset.p0.i32(ptr noundef nonnull align 1 dereferenceable(16) %_6.i.i, i8 0, i32 16, i1 false), !noalias !149
  %_18.i2.i = icmp samesign eq i32 %len_rounded_down.i.i, 0
  br i1 %_18.i2.i, label %bb14.i.i, label %bb12.i.i.preheader

bb12.i.i.preheader:                               ; preds = %bb2.i.i
  %3 = add nsw i32 %len_rounded_down.i.i, -16
  %4 = lshr exact i32 %3, 4
  %5 = add nuw nsw i32 %4, 1
  %xtraiter = and i32 %5, 3
  %lcmp.mod.not = icmp eq i32 %xtraiter, 0
  br i1 %lcmp.mod.not, label %bb12.i.i.prol.loopexit, label %bb12.i.i.prol

bb12.i.i.prol:                                    ; preds = %bb12.i.i.preheader, %bb12.i.i.prol
  %_20.sroa.0.0.i3.i.prol = phi ptr [ %_24.i.i.prol, %bb12.i.i.prol ], [ %buf, %bb12.i.i.preheader ]
  %prol.iter = phi i32 [ %prol.iter.next, %bb12.i.i.prol ], [ 0, %bb12.i.i.preheader ]
  %_24.i.i.prol = getelementptr inbounds nuw i8, ptr %_20.sroa.0.0.i3.i.prol, i32 16
  call void @llvm.memcpy.p0.p0.i32(ptr nonnull align 1 %_20.sroa.0.0.i3.i.prol, ptr nonnull align 1 %_6.i.i, i32 16, i1 true)
  %prol.iter.next = add i32 %prol.iter, 1
  %prol.iter.cmp.not = icmp eq i32 %prol.iter.next, %xtraiter
  br i1 %prol.iter.cmp.not, label %bb12.i.i.prol.loopexit, label %bb12.i.i.prol, !llvm.loop !152

bb12.i.i.prol.loopexit:                           ; preds = %bb12.i.i.prol, %bb12.i.i.preheader
  %_20.sroa.0.0.i3.i.unr = phi ptr [ %buf, %bb12.i.i.preheader ], [ %_24.i.i.prol, %bb12.i.i.prol ]
  %6 = icmp ult i32 %3, 48
  br i1 %6, label %bb14.i.i, label %bb12.i.i

bb12.i.i:                                         ; preds = %bb12.i.i.prol.loopexit, %bb12.i.i
  %_20.sroa.0.0.i3.i = phi ptr [ %_24.i.i.3, %bb12.i.i ], [ %_20.sroa.0.0.i3.i.unr, %bb12.i.i.prol.loopexit ]
  %_24.i.i = getelementptr inbounds nuw i8, ptr %_20.sroa.0.0.i3.i, i32 16
  call void @llvm.memcpy.p0.p0.i32(ptr nonnull align 1 %_20.sroa.0.0.i3.i, ptr nonnull align 1 %_6.i.i, i32 16, i1 true)
  %_24.i.i.1 = getelementptr inbounds nuw i8, ptr %_20.sroa.0.0.i3.i, i32 32
  call void @llvm.memcpy.p0.p0.i32(ptr nonnull align 1 %_24.i.i, ptr nonnull align 1 %_6.i.i, i32 16, i1 true)
  %_24.i.i.2 = getelementptr inbounds nuw i8, ptr %_20.sroa.0.0.i3.i, i32 48
  call void @llvm.memcpy.p0.p0.i32(ptr nonnull align 1 %_24.i.i.1, ptr nonnull align 1 %_6.i.i, i32 16, i1 true)
  %_24.i.i.3 = getelementptr inbounds nuw i8, ptr %_20.sroa.0.0.i3.i, i32 64
  call void @llvm.memcpy.p0.p0.i32(ptr nonnull align 1 %_24.i.i.2, ptr nonnull align 1 %_6.i.i, i32 16, i1 true)
  %_18.i.i.3 = icmp eq ptr %_24.i.i.3, %_24.i1.i
  br i1 %_18.i.i.3, label %bb14.i.i, label %bb12.i.i

bb14.i.i:                                         ; preds = %bb12.i.i.prol.loopexit, %bb12.i.i, %bb2.i.i
  call void @llvm.lifetime.end.p0(ptr nonnull %_6.i.i)
  br label %bb3.i.i

bb25.i.i:                                         ; preds = %bb25.i.i.prol.loopexit, %bb25.i.i
  %_41.sroa.0.0.i5.i = phi ptr [ %_45.i.i.7, %bb25.i.i ], [ %_41.sroa.0.0.i5.i.unr, %bb25.i.i.prol.loopexit ]
  %_45.i.i = getelementptr inbounds nuw i8, ptr %_41.sroa.0.0.i5.i, i32 1
  store volatile i8 0, ptr %_41.sroa.0.0.i5.i, align 1, !alias.scope !144
  %_45.i.i.1 = getelementptr inbounds nuw i8, ptr %_41.sroa.0.0.i5.i, i32 2
  store volatile i8 0, ptr %_45.i.i, align 1, !alias.scope !144
  %_45.i.i.2 = getelementptr inbounds nuw i8, ptr %_41.sroa.0.0.i5.i, i32 3
  store volatile i8 0, ptr %_45.i.i.1, align 1, !alias.scope !144
  %_45.i.i.3 = getelementptr inbounds nuw i8, ptr %_41.sroa.0.0.i5.i, i32 4
  store volatile i8 0, ptr %_45.i.i.2, align 1, !alias.scope !144
  %_45.i.i.4 = getelementptr inbounds nuw i8, ptr %_41.sroa.0.0.i5.i, i32 5
  store volatile i8 0, ptr %_45.i.i.3, align 1, !alias.scope !144
; ...
  store volatile i8 0, ptr %_45.i.i.4, align 1, !alias.scope !144
  store volatile i8 0, ptr %_45.i.i.5, align 1, !alias.scope !144
  store volatile i8 0, ptr %_45.i.i.6, align 1, !alias.scope !144
}
