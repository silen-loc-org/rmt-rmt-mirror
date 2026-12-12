fun ai(n: Int) = Integer.valueOf(n)

fun a1(n: Int): Int { n.also { }; return 1 }
fun a2(n: Int): Int { ai(n).also { }; return 1 }
fun a3(n: Int): Int { n.let { it + 1 }; return 2 }
fun a4(n: Int): Int { n.run { }; return 3 }
fun a5(n: Int): Int { var s = 0; n.also { }; s = 4; return s }
fun a6(n: Int): Int { var s = 0; (0..n).forEach { }; s = 5; return s }
fun a7(n: Int): Int { var s = 0; repeat(n) { }; s = 6; return s }
fun a8(n: Int): Int { n.also { }; println(n); return 7 }
fun a9(n: Int): Int { println(n); println(n + 1); return 8 }
fun a10(n: Int): Int { n.also { }; val x = 2; return x }
fun a11(n: Int): Int { n.also { }; val x = n + 2; return x }

fun main() {
    println(a1(1)); println(a2(2)); println(a3(3)); println(a4(4)); println(a5(5))
    println(a6(6)); println(a7(7)); println(a8(8)); println(a9(9)); println(a10(10)); println(a11(11))
}
