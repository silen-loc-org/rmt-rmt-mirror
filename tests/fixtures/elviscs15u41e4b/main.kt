fun nest(s: String?, t: String?): CharSequence = s ?: t ?: "x"

fun callRight(s: String?, t: String?): CharSequence {
    val c: CharSequence = s ?: t ?: "k"
    return c
}

fun argRight(s: String?, t: String?): Int = takes(s ?: t ?: "y")

fun takes(c: CharSequence): Int = c.length

fun anyLocal(s: String?): Any {
    val a: Any = s ?: "w"
    return a
}

fun main() {
    println(nest(null, "t"))
    println(callRight(null, null))
    println(argRight(null, null))
    println(anyLocal(null))
}
