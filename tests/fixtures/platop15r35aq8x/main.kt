fun ai(n: Int) = Integer.valueOf(n)
fun al(n: Long) = java.lang.Long.valueOf(n)
fun takes(x: Int) = x + 1
fun takesL(x: Long) = x + 1L
fun takesA(x: Any) = x.toString()

fun f_abs(n: Int): Int = Math.abs(ai(n))

fun f_and_infix(n: Int): Int = ai(n) and 1

fun f_any_arg(n: Int): String = takesA(ai(n))

fun f_arr_idx(n: Int): Int = intArrayOf(1,2,3)[ai(n)]

fun f_bool_eq_true(n: Int): Boolean = java.lang.Boolean.valueOf(n > 0) == true

fun f_bool_if(n: Int): Int { val b = java.lang.Boolean.valueOf(n > 0); return if (b) 1 else 2 }

fun f_bool_not(n: Int): Boolean = !java.lang.Boolean.valueOf(n > 0)

fun f_bool_or(n: Int): Boolean = java.lang.Boolean.valueOf(n > 0) || false

fun f_cmpto(n: Int): Int = ai(n).compareTo(ai(n))

fun f_div(n: Int): Int = ai(n) / 2

fun f_elvis(n: Int): Int = ai(n) ?: 3

fun f_eq_zero(n: Int): Boolean = ai(n) == 0

fun f_eqplat_plat(n: Int): Boolean = ai(n) == ai(n)

fun f_gt(n: Int): Boolean = ai(n) > 2

fun f_hash(n: Int): Int = ai(n).hashCode()

fun f_if_cmp(n: Int): Int = if (ai(n) > 1) 1 else 2

fun f_local_arg(n: Int): Int { val v = ai(n); return takes(v) }

fun f_local_cmp(n: Int): Boolean { val v = ai(n); return v < 3 }

fun f_local_compare_ints(n: Int): Boolean { val v = ai(n); return v == n }

fun f_local_dbl(n: Int): Double { val v = ai(n); return v.toDouble() }

fun f_local_decl(n: Int): Int { val x: Int = ai(n); return x }

fun f_local_sub1(n: Int): Int { val v = ai(n); return v - 1 }

fun f_local_toLong(n: Int): Long { val v = ai(n); return v.toLong() }

fun f_long_arg(n: Int): Long = takesL(java.lang.Long.valueOf(n.toLong()))

fun f_long_cmp_call(n: Int): Boolean = al(n.toLong()) == 3L

fun f_long_eq_local(n: Int): Boolean { val v = java.lang.Long.valueOf(n.toLong()); return v == 3L }

fun f_long_lt(n: Int): Boolean = java.lang.Long.valueOf(n.toLong()) < 3L

fun f_long_plus_call(n: Int): Long = al(n.toLong()) + 1L

fun f_long_ret(n: Int): Long = java.lang.Long.valueOf(n.toLong())

fun f_long_toint(n: Int): Int = java.lang.Long.valueOf(n.toLong()).toInt()

fun f_lt_right(n: Int): Boolean = 2 < ai(n)

fun f_ne_var(n: Int): Boolean = ai(n) != n

fun f_neplat_plat(n: Int): Boolean = ai(n) != ai(n)

fun f_notnull(n: Int): Int = ai(n)!!

fun f_nul_eq(n: Int): Boolean = ai(n) == null

fun f_println(n: Int) { println(ai(n)) }

fun f_rem(n: Int): Int = ai(n) % 3

fun f_ret(n: Int): Int = ai(n)

fun f_ret_block(n: Int): Int { return ai(n) }

fun f_shl(n: Int): Int = ai(n) shl 1

fun f_strplus(n: Int): String = "x" + ai(n)

fun f_sub(n: Int): Int = ai(n) - 1

fun f_sub_right(n: Int): Int = 1 - ai(n)

fun f_tmpl(n: Int): String { val x = ai(n); return "v=$x" }

fun f_tmpl_call(n: Int): String = "v=${ai(n)}"

fun f_toByte(n: Int): Byte = ai(n).toByte()

fun f_toFloat(n: Int): Float = ai(n).toFloat()

fun f_toLongCmp(n: Int): Boolean = ai(n).toLong() == 3L

fun f_tostr(n: Int): String = ai(n).toString()

fun f_var_add_assign(n: Int): Int { var v = ai(n); v += 2; return v }

fun f_var_eq(n: Int): Boolean = n != ai(n)

fun f_var_inc(n: Int): Int { var v = ai(n); v = v + 1; return v }

fun f_var_plain(n: Int): Int { var v = ai(n); v = 7; return v }

fun f_zero_eq(n: Int): Boolean = 0 == ai(n)

fun f_arr_of(n: Int): Array<Int> = arrayOf(ai(n))

fun f_bool_eq_bool(n: Int): Boolean = java.lang.Boolean.valueOf(n > 0) == java.lang.Boolean.valueOf(n > 1)

fun f_bool_eq_plain(n: Int): Boolean = java.lang.Boolean.valueOf(n > 0) == (n > 1)

fun f_bool_local_decl(n: Int): Boolean { val b: Boolean = java.lang.Boolean.valueOf(n > 0); return b }

fun f_bool_ret_block(n: Int): Boolean { return java.lang.Boolean.valueOf(n > 0) }

fun f_bool_ret_expr(n: Int): Boolean = java.lang.Boolean.valueOf(n > 0)

fun f_eq_ai_long(n: Int): Boolean = al(n.toLong()) == 3L

fun f_eq_true_and(n: Int): Boolean = ai(n) == 3 && true

fun f_gt_plat_plat(n: Int): Boolean = ai(n) > ai(n)

fun f_if_eq3(n: Int): Int = if (ai(n) == 3) 1 else 2

fun f_if_local_bool(n: Int): Int { val b = java.lang.Boolean.valueOf(n > 0); return if (b == true) 1 else 2 }

fun f_java_max(n: Int): Int = Math.max(ai(n), 3)

fun f_list_of(n: Int): List<Int> = listOf(ai(n))

fun f_local_eq_local(n: Int): Boolean { val x = ai(n); val y = ai(n); return x == y }

fun f_local_long_ret(n: Int): Long { val v: Long = al(n.toLong()); return v }

fun f_local_neq_zero(n: Int): Boolean { val x = ai(n); return x != 0 }

fun f_local_tmpl2(n: Int): String { val x = ai(n); return "$x and ${x}" }

fun f_local_zero_eq(n: Int): Boolean { val x = ai(n); return 0 == x }

fun f_long_arg_local(n: Int): Long { val v = al(n.toLong()); return takesL(v) }

fun f_long_cmp_local(n: Int): Boolean { val v = al(n.toLong()); return v == 3L }

fun f_long_neg(n: Int): Long = -al(n.toLong())

fun f_long_tmpl(n: Int): String = "${al(n.toLong())}"

fun f_lt_long(n: Int): Boolean = al(n.toLong()) < 3L

fun f_mul_long(n: Int): Long = al(n.toLong()) * 2L

fun f_ne_long_plat(n: Int): Boolean = al(n.toLong()) != 3L

fun f_neg_plat(n: Int): Int = -ai(n)

fun f_objects_eq(n: Int): Boolean = java.util.Objects.equals(ai(n), 3)

fun f_plus_plat_plat(n: Int): Int = ai(n) + ai(n)

fun f_println_eq(n: Int) { println(ai(n) == 3) }

fun f_ret_long_block(n: Int): Long { return al(n.toLong()) }

fun f_ret_long_expr(n: Int): Long = al(n.toLong())

fun f_to_double_long(n: Int): Double = al(n.toLong()).toDouble()

fun f_to_int_long(n: Int): Int = al(n.toLong()).toInt()

fun f_var_long(n: Int): Long { var v = al(n.toLong()); v = 5L; return v }


fun main() {
    println(f_eqplat_plat(1) == f_eqplat_plat(1))
}
