package p

class LF(val xs: List<String>, val c: Int = 0, val target: String = "t") : RuntimeException()

fun wrap(xs: List<String>, e: Int, t: String): LF = LF(xs.map { it.uppercase() }, c = e, target = t)

fun boom(xs: List<String>): Nothing {
    throw LF(xs.map { it + "!" }, c = 1)
}

fun block(xs: List<String>, e: Int): LF {
    return LF(xs.map { it.trim() }, c = e)
}
