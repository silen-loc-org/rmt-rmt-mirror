interface Transformer<A, R> {
    fun apply(a: A): R
}

class Holder<T>(val value: T)

fun flagsOf(xs: List<Pair<Boolean, Char>>): List<Boolean> = xs.map { it.first && it.second == 'y' }

fun scoreOf(p: Pair<Int, Int>): Int = p.first * p.second + p.second

fun ratio(p: Pair<Double, Double>): Double = p.first / p.second

fun check(p: Pair<Long, Long>): Boolean = p.first > p.second || p.first == 0L

fun pick(p: Pair<Boolean, Boolean>): String = if (p.first || p.second) "some" else "none"

fun main() {
    val pairs = object : Transformer<Pair<Int, Int>, Int> {
        override fun apply(a: Pair<Int, Int>): Int = a.first * a.second
    }
    println(pairs.apply(6 to 7))
    println(flagsOf(listOf(true to 'y', false to 'n', true to 'x')))
    val nums = listOf(Pair(2, 3), Pair(4, 5))
    println(nums.map { it.first * it.second })
    println(nums.sumOf { it.first * it.second })
    println(scoreOf(4 to 5))
    println(ratio(3.0 to 2.0))
    println(check(5L to 2L))
    println(check(0L to 9L))
    println(pick(false to true))
    println(pick(false to false))
    val h = Holder(Pair(7, 8))
    println(h.value.first * h.value.second)
    val lp = listOf(Pair(1L, 2L), Pair(3L, 4L))
    println(lp.map { it.first + it.second })
}
