fun f(s: String): String = try {
    val n = s.trim()
    n + "a"
} catch (e: IllegalStateException) {
    "b"
}

fun g(s: String, mode: Int): String = try {
    val n = s.trim()
    when (mode) {
        1 -> n + "a"
        else -> n
    }
} catch (e: IllegalStateException) {
    "b"
} catch (e: Exception) {
    "c"
}

class A(val s: String) {
    fun h(): String = try {
        val n = s.trim()
        n + "a"
    } catch (e: IllegalStateException) {
        "b"
    }
}
