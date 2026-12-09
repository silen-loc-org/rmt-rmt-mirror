// `run` on primitive receivers in statements and val initializers: literals and Int, Long, Double locals.
fun literalThis() {
    5.run { this + 1 }
}

fun intLocalPrint() {
    val xi = 5
    xi.run { println(this) }
}

fun longLocalValue() {
    val xl = 3L
    val r = xl.run { this * 2L }
    println(r)
}

fun doubleLocal() {
    val xd = 2.5
    xd.run { println(this * 2) }
}

fun literalLong() {
    val r = 9.run { toLong() + 1L }
    println(r)
}

fun main() {
    literalThis()
    intLocalPrint()
    longLocalValue()
    doubleLocal()
    literalLong()
    7.run { println("u") }
}
