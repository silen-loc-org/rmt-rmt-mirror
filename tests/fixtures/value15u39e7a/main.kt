@JvmInline
value class Half(val raw: Int) {
    fun mapped(xs: List<Int>): List<Int> = xs.map { it * raw }
    fun filtered(xs: List<Int>): List<Int> = xs.filter { it > raw }
}

fun main() {
    println(Half(3).mapped(listOf(1, 2)))
    println(Half(2).filtered(listOf(1, 2, 3, 4)))
}
