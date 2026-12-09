fun wide(a: Long, n: Int) {
    println(a.let { it * 2L })
    println(run { a + 1L })
    println(a.let { r -> r })
    println(a.toDouble().let { it / 3 })
}

fun main() {
    wide(3L, 4)
}
