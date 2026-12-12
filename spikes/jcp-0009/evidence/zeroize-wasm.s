	.globl	jb_drop_plain
	.type	jb_drop_plain,@function
jb_drop_plain:
	.functype	jb_drop_plain () -> ()
	.local  	i32
	global.get	__stack_pointer
	i32.const	16
	i32.sub 
	local.tee	0
	i32.const	90
	i32.store8	15
	local.get	0
	i32.const	15
	i32.add 
	local.set	0
	#APP
	#NO_APP
	end_function

	.section	.text.jb_drop_secret,"",@
	.globl	jb_drop_secret
	.type	jb_drop_secret,@function
jb_drop_secret:
	.functype	jb_drop_secret () -> ()
	.local  	i32, i32
	global.get	__stack_pointer
	i32.const	48
	i32.sub 
	local.tee	0
	i32.const	90
	i32.store8	47
	local.get	0
	i32.const	47
	i32.add 
	local.set	1
	#APP
	#NO_APP
	local.get	0
	i32.const	0
	i32.store8	46
	local.get	0
	i32.const	0
	i32.store8	45
	local.get	0
	i32.const	0

	.globl	jb_wipe_plain
	.type	jb_wipe_plain,@function
jb_wipe_plain:
	.functype	jb_wipe_plain (i32, i32) -> ()
	block   	
	local.get	1
	i32.eqz
	br_if   	0
	local.get	1
	i32.eqz
	br_if   	0
	local.get	0
	i32.const	0
	local.get	1
	memory.fill	0
.LBB8_3:
	end_block
	end_function

	.section	.text.jb_wipe_zeroize,"",@
	.globl	jb_wipe_zeroize
	.type	jb_wipe_zeroize,@function
jb_wipe_zeroize:
	.functype	jb_wipe_zeroize (i32, i32) -> ()
	.local  	i32, i32, i32, i32, i32
	global.get	__stack_pointer
	i32.const	16
	i32.sub 
	local.set	2
	local.get	1
	i32.const	15
	i32.and 
	local.set	3
	local.get	0
	local.get	1
	i32.const	2147483632
	i32.and 
	local.tee	4
	i32.add 
	local.set	5
	block   	
	local.get	1
	i32.const	15
	i32.le_u
	br_if   	0
