// `apply` on a `Long` or `Double` primitive receiver (row 15u22c6a: refused before). One wide `apply` per function:
// a method with two of them takes different slots from kotlinc's (row 15u22c6ab).
fun stmt() {
    val x = 2L
    x.apply { }
    println(x)
}

fun arg() {
    println(2.5.apply { })
}

fun value(): Long {
    val y = 3L
    val z = y.apply { }
    return z
}

fun body() {
    val d = 1.5
    d.apply { println("b") }
    println(d)
}

fun ret(a: Long): Long {
    return a.apply { }
}

fun dbl(b: Double): Double = b.apply { }

fun main() {
    stmt()
    arg()
    println(value())
    body()
    println(ret(3L))
    println(dbl(1.25))
}
