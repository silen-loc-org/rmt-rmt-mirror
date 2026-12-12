enum class St { X, Y, Z }

fun f(before: St?): Int {
    return when (before) {
        null -> 1
        else -> 2
    }
}

fun g(before: St?) {
    when (before) {
        null -> println("null")
        else -> println("other")
    }
}

fun main() {
    println(f(null))
    println(f(St.X))
    g(null)
    g(St.Y)
}
