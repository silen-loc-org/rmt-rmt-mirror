enum class St { X, Y }

fun f(before: St, e: Any): Int {
    val next: Int? = when (before) {
        St.X -> when (e) {
            is String -> 1
            is Long -> 2
            else -> null
        }
        else -> null
    }
    val z = 1
    return z + (next ?: 0)
}

fun main() {
    println(f(St.X, "a"))
}
