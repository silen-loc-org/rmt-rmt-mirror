class Box(val name: String?)

fun pick(s: String?): CharSequence = s ?: "x"

fun lam(xs: List<String?>): String =
    xs.joinToString { it ?: "?" }

fun takesCs(c: CharSequence): Int = c.length

fun viaArg(s: String?): Int = takesCs(s ?: "y")

fun viaVal(s: String?): Int {
    val c: CharSequence = s ?: "z"
    return c.length
}

fun viaAny(s: String?): Any = s ?: "w"

fun kclass(b: Box): Any = b.name ?: "q"

fun main() {
    println(pick(null))
    println(lam(listOf("a", null)))
    println(viaArg(null))
    println(viaVal(null))
    println(viaAny(null))
    println(kclass(Box(null)))
    val xs = listOf(Box("a"), Box(null))
    println(xs.joinToString(prefix = "[", postfix = "]") { it.name ?: "?" })
}
