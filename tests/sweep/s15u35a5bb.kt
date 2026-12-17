// Inline run and let returning null, read by an elvis, a safe call and a plain read: the null tests fold at run time too.
fun first(): String {
    val h: String? = run { null }
    return h ?: "n"
}

fun second(c: Boolean): String {
    val h: String? = run { if (c) null else null }
    return h ?: "n"
}

fun third(): String {
    val h: String? = "x".let { null }
    return h ?: "n"
}

fun fourth(): Int {
    val h: String? = run { null }
    return h?.length ?: -1
}

fun main() {
    println(first())
    println(second(true))
    println(second(false))
    println(third())
    println(fourth())
}
