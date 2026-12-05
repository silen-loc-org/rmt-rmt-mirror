package p

fun f(x: String?, y: String): String =
    if (x == null) y else {
        val e = (x + "!").trim()
        e + y
    }

fun g(x: String?, y: String): String {
    val u = x ?: y
    return if (u == y) u else {
        val e = u.trim()
        e + y
    }
}
