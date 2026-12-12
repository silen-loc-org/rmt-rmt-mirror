fun sub(a: Int, b: Int): Int {
    return a - minOf(b, 0)
}

fun add(a: Long, b: Long): Long {
    return a + maxOf(b, 7L)
}

fun main() {
    println(sub(3, 4))
    println(add(1L, 2L))
}
