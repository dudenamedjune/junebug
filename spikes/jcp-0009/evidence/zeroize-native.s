	.globl	jb_drop_plain
	.prefalign	4, .Lfunc_end25, nop
	.type	jb_drop_plain,@function
jb_drop_plain:
	.cfi_startproc
	movb	$90, -1(%rsp)
	leaq	-1(%rsp), %rax
	#APP
	#NO_APP
	retq
.Lfunc_end25:
	.size	jb_drop_plain, .Lfunc_end25-jb_drop_plain
	.cfi_endproc

	.section	.text.jb_drop_secret,"ax",@progbits
	.globl	jb_drop_secret
	.prefalign	4, .Lfunc_end26, nop
	.type	jb_drop_secret,@function
jb_drop_secret:
	.cfi_startproc
	movb	$90, -32(%rsp)
	leaq	-32(%rsp), %rax
	#APP
	#NO_APP
	movb	$0, -32(%rsp)
	movb	$0, -1(%rsp)
	movb	$0, -2(%rsp)
	movb	$0, -3(%rsp)
	movb	$0, -4(%rsp)
	movb	$0, -5(%rsp)
	movb	$0, -6(%rsp)
	movb	$0, -7(%rsp)
	movb	$0, -8(%rsp)
	movb	$0, -9(%rsp)
	movb	$0, -10(%rsp)
	movb	$0, -11(%rsp)
	movb	$0, -12(%rsp)
	movb	$0, -13(%rsp)
	movb	$0, -14(%rsp)
	movb	$0, -15(%rsp)
	movb	$0, -16(%rsp)
	movb	$0, -17(%rsp)
	movb	$0, -18(%rsp)
	movb	$0, -19(%rsp)
	movb	$0, -20(%rsp)

	.globl	jb_wipe_plain
	.prefalign	4, .Lfunc_end27, nop
	.type	jb_wipe_plain,@function
jb_wipe_plain:
	.cfi_startproc
	testq	%rsi, %rsi
	je	.LBB27_1
	movq	%rsi, %rdx
	xorl	%esi, %esi
	jmpq	*memset@GOTPCREL(%rip)
.LBB27_1:
	retq
.Lfunc_end27:
	.size	jb_wipe_plain, .Lfunc_end27-jb_wipe_plain
	.cfi_endproc

	.section	.text.jb_wipe_zeroize,"ax",@progbits
	.globl	jb_wipe_zeroize
	.prefalign	4, .Lfunc_end28, nop
	.type	jb_wipe_zeroize,@function
jb_wipe_zeroize:
	.cfi_startproc
	pushq	%rbx
	.cfi_def_cfa_offset 16
	.cfi_offset %rbx, -16
	movq	%rsi, %rdx
	movq	%rdi, %rbx
	xorl	%esi, %esi
	callq	*memset@GOTPCREL(%rip)
	#APP

	# rbx

	#NO_APP
	popq	%rbx
	.cfi_def_cfa_offset 8
	retq
.Lfunc_end28:
	.size	jb_wipe_zeroize, .Lfunc_end28-jb_wipe_zeroize
	.cfi_endproc

	.section	.text.main,"ax",@progbits
	.globl	main
	.prefalign	4, .Lfunc_end29, nop
	.type	main,@function
