fun ai(n: Int) = Integer.valueOf(n)

fun eq(n: Int): Boolean = ai(n) == 3

fun eqx(n: Int): Boolean = Integer.valueOf(n) == 3

fun ne(n: Int): Boolean = ai(n) != 3

fun bool(n: Int): Boolean = java.lang.Boolean.valueOf(n > 0) && true

fun mul(n: Int): Int = ai(n) * 2

fun tol(n: Int): Long = ai(n).toLong()

fun lng(n: Int): Long = java.lang.Long.valueOf(n.toLong()) + 1L

fun main() {
    println(eq(3))
    println(eqx(4))
    println(ne(3))
    println(bool(1))
    println(mul(5))
    println(tol(6))
    println(lng(7))
}
