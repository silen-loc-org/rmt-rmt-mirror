package p

fun e5(s: String?, n: String): String = s ?: error(
    "missing '$n' here")
