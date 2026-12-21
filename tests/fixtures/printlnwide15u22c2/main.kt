fun wide(a: Long, n: Int) {
    println(if (n > 2) a else 2L)
    println(maxOf(a, 2L))
}

fun main() {
    wide(3L, 4)
}
