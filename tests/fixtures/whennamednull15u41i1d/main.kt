enum class St { X, Y, Z }

fun f(e: St?): Int {
    return when (val x = e) {
        St.X -> 1
        null -> 2
        else -> 3
    }
}

fun g(e: St?): Int {
    return when (val x = e) {
        null -> 4
        else -> 5
    }
}

fun main() {
    println(f(null))
    println(f(St.X))
    println(f(St.Z))
    println(g(null))
    println(g(St.Y))
}
