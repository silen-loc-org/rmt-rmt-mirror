// run, let-style inline calls and with() whose lambda is null with a nullable declared type.
fun pick(flag: Boolean): String? {
    val h: String? = run { if (flag) "yes" else null }
    return h
}

fun main() {
    val h: String? = run { null }
    println(h)
    val k = run<String?> { null }
    println(k)
    val w: String? = with("x") { null }
    println(w)
    val i: Int? = run { null }
    println(i)
    println(pick(true))
    println(pick(false))
}
