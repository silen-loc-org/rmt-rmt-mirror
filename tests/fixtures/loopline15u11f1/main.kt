fun a(n: Int) { for (i in 0 until n) print(i); println("") }
fun b(m: Map<Int, String>) { for ((k, v) in m) print("$k=$v "); println("") }
fun c(xs: List<Int>) { for (x in xs) print(x); println("") }
fun d(n: Int) { var i = 0; while (i < n) { i++ }; println("") }
fun e(n: Int) { for (i in 0 until n) { print(i) }; println("") }
fun f(xs: List<Int>) { for (x in xs) print(x); print("z") }
fun g(xs: List<Int>): Int { var n = 0; for (x in xs) { n += x }; return n }
fun main() { a(2); b(mapOf(1 to "a")); c(listOf(1)); d(2); e(1); f(listOf(2)); println(g(listOf(1, 2))) }
