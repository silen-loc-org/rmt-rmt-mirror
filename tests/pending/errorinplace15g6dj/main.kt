package p

fun e5(s: String?, n: String): String = s ?: error(
    "missing '$n' here")
fun e8(n: String): Nothing = error("missing '$n'")
