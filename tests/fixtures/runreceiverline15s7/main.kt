class Resp(val body: String) {
    fun size(): Int = body.length
}

fun send(s: String): Resp = Resp(s)

fun f(s: String, mode: Int): Int = when (mode) {
    1 -> send(s)
        .run { size() + 1 }
    else -> send(s)
        .run { size() }
}

fun g(s: String): Int = send(s)
    .run { size() + 1 }

fun h(s: String): Int {
    val r = send(s)
        .let { it.size() }
    return r
}
