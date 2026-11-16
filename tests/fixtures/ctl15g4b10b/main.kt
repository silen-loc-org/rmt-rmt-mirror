class B(val stream: String, val n: Int)

fun pick(b: B, s: String?): String {
    val content = if (b.n == 0) s!! else b.stream
    return content
}

fun pick2(b: B): String = if (b.n == 0) "zero" else b.stream

class S(val a: Boolean, val b: Boolean)

fun pick3(s: S): String =
    when {
        s.a || s.b -> "x"
        else -> "y"
    }

fun main() {
    println(pick(B("q", 1), "s"))
    println(pick2(B("q", 0)))
    println(pick3(S(false, true)))
}
