const val M = 5
fun a1(p: Int): Boolean = p in 1..5
fun a2(p: Int): Boolean = p in 1..M
fun a3(p: Int): Boolean = p <= 5
fun a4(p: Int): Boolean = p < 6
fun a5(p: Int): Boolean = p in 1 until 5
fun a6(p: Int): Boolean = p > 1 && p < 6
fun a7(p: Int, q: Int): Boolean = p > 1 && q < 6
fun a8(p: Int, q: Int): Boolean = p > 1 || q < 6
fun a9(p: Int, q: Int): Boolean = p > 1 && q <= 5
fun b1(p: Int, n: Int): Boolean = p in 1..n
fun b2(p: Int): Boolean = p in 1..5 && p != 3
fun b3(p: Int): Boolean { val r = p in 1..5; return r }
fun b4(p: Int): Boolean { if (p in 1..5) return true; return false }
fun b5(p: Int, q: Int): Boolean = p > q && q < 6 && p < 9
fun b6(p: Int, q: Int): Boolean = p > q || q < 6 || p < 9
fun main() { println(a1(2)); println(a2(2)); println(a3(2)); println(a4(2)); println(a5(2)); println(a6(2)); println(a7(2,3)); println(a8(2,3)); println(a9(2,3)); println(b1(2,3)); println(b2(2)); println(b3(2)); println(b4(2)); println(b5(2,3)); println(b6(2,3)) }
