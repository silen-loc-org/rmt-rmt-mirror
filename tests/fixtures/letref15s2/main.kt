class R(val h: String?) {
    fun header(n: String): String? = h
    fun body(b: String): R = R(b)
}

fun both(a: String, b: String): Boolean = a.isEmpty() and b.isEmpty()

fun either(a: Boolean, b: Boolean): Boolean = a or b xor true

fun <T> f(r: R, lookup: (String) -> T?): R =
    r.header("e")
        ?.let(lookup)
        ?.let { found -> r.body("x" + r.h) }
        ?: R("u").body("v" + r.h)

fun main() {
    println(both("", "x"))
    println(either(false, true))
    println(f(R("a")) { it + "1" }.h)
}
