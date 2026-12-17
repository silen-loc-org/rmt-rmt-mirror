// Inline run and let returning a literal, or an if of literals, read by an elvis, a safe call, a `!!` and a plain read.
fun f(): String = "x"

fun first(): String {
    val h: String? = run { "x" }
    return h ?: "n"
}

fun second(): String {
    val h: String? = "x".let { "y" }
    return h ?: "n"
}

fun third(c: Boolean): String {
    val h: String? = if (c) "a" else "b"
    return h ?: "n"
}

fun fourth(c: Boolean): String {
    val h: String? = run { if (c) "a" else "b" }
    return h ?: "n"
}

fun fifth(): Int {
    val h: String? = run { "xyz" }
    return h?.length ?: -1
}

fun sixth(): String {
    val h: String? = run { "q" }
    return h!!
}

fun seventh(): String? {
    val h: String? = run { "r" }
    return h
}

fun eighth(): String {
    val h: String? = run { f() }
    return h ?: "n"
}

fun main() {
    println(first())
    println(second())
    println(third(true))
    println(third(false))
    println(fourth(true))
    println(fourth(false))
    println(fifth())
    println(sixth())
    println(seventh())
    println(eighth())
}
