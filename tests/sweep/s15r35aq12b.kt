fun ai(n: Int) = Integer.valueOf(n)

fun b1(n: Int): Int { n.also { }; return 1 }
fun b2(n: Int): Int { ai(n).also { }; return n + 1 }
fun b3(n: Int): Int { n.let { it * 2 }; return 3 }
fun b4(n: Int): Int { var s = 0; n.also { }; s = n + 4; return s }
fun b5(n: Int): Int { var s = 0; (0..n).forEach { }; s = 5; return s }
fun b6(n: Int): Int { var s = 0; repeat(n) { }; val t = n * 6; return t + s }
fun b7(n: Int): Int { n.also { }; println(n); return 7 }

fun main() {
    println(b1(1)); println(b2(2)); println(b3(3)); println(b4(4)); println(b5(5))
    println(b6(6)); println(b7(7))
}
