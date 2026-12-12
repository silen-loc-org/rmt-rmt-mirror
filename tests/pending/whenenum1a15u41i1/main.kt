enum class St { X, Y }

fun f(before: St): Int {
    val next: Int = when (before) {
        St.X -> 1
        else -> 2
    }
    return next
}

fun main() {
    println(f(St.X))
}
