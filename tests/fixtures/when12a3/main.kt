fun blockReturn(n: Int): Int {
    return when (n) {
        1 -> 5
        else -> 6
    }
}

fun whenThenReturn(n: Int): Int {
    when (n) {
        1 -> println("x")
        else -> println("y")
    }
    return 3
}

fun main() {
    println(blockReturn(1))

    whenThenReturn(1)
}
