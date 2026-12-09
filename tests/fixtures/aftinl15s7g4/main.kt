fun f1(xs: List<Int>): List<Int> = xs.filter { it > 0 }.plus(2)

fun f2(xs: List<Int>): Int = xs.map { it + 1 }.indexOf(1)

fun f3(xs: MutableList<Int>): Int = xs.apply { add(1) }.indexOf(1)

fun main() {
    println(f1(listOf(1)))
    println(f2(listOf(1)))
    println(f3(mutableListOf(1)))
}
