interface Transformer<A, R> {
    fun apply(a: A): R
}

class Box<T>(val item: T)

fun topInt(p: Pair<Int, Int>): Int = p.first * p.second

fun topBool(p: Pair<Boolean, Char>): Boolean = p.first && p.second == 'y'

fun topLong(p: Pair<Long, Long>): Long = p.first + p.second

fun topDouble(p: Pair<Double, Double>): Double = p.first * p.second

fun topCmp(p: Pair<Int, Int>): Boolean = p.first < p.second

fun topOr(p: Pair<Boolean, Boolean>): Boolean = p.first || p.second

fun topIf(p: Pair<Int, Int>): String = if (p.first == 3) "three" else "other"

fun topChar(t: Triple<Char, Int, Boolean>): Boolean = t.first == 'a' && t.third

fun main() {
    println(topInt(6 to 7))
    println(topBool(true to 'y'))
    println(topLong(3L to 4L))
    println(topDouble(1.5 to 2.0))
    println(topCmp(2 to 5))
    println(topOr(false to true))
    println(topIf(3 to 4))
    println(topChar(Triple('a', 1, true)))
    val pairs = object : Transformer<Pair<Int, Int>, Int> {
        override fun apply(a: Pair<Int, Int>): Int = a.first * a.second
    }
    println(pairs.apply(6 to 7))
    val flags = listOf(Triple(true, 'y', 1.0f), Triple(false, 'n', 2.0f))
    println(flags.map { it.first && it.second == 'y' })
    val nums = listOf(Pair(2, 3), Pair(4, 5))
    println(nums.map { it.first + it.second })
    println(nums.sumOf { it.first * it.second })
    val ls = listOf(Pair(1L, 2L))
    println(ls.map { it.first + it.second })
    val box = Box(Pair(5, 6))
    println(box.item.first * box.item.second)
}
