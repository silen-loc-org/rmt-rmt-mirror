// `for ((i, v) in x.withIndex())` over an array (Array<T>, primitive arrays), a Set and a List, with `_` components.
fun arrParam(a: Array<Int>) {
    for ((i, v) in a.withIndex()) println("$i:$v")
}

fun main() {
    val a: Array<Int> = arrayOf(1, 2, 3)
    for ((i, v) in a.withIndex()) println("$i:$v")
    println(a.size)
    arrParam(a)
    val ints = intArrayOf(5, 6)
    for ((i, v) in ints.withIndex()) println(i + v)
    val names: Array<String> = arrayOf("x", "y")
    for ((i, s) in names.withIndex()) println("$i=$s")
    val longs: Array<Long> = arrayOf(1L, 2L)
    for ((i, s) in longs.withIndex()) println(i.toLong() + s)
    val ls = longArrayOf(7L)
    for ((i, s) in ls.withIndex()) println("$i/$s")
    val nullable = arrayOf<Int?>(1, null)
    for ((i, s) in nullable.withIndex()) println("$i ${s ?: -1}")
    for ((i, _) in a.withIndex()) println(i)
    for ((_, x) in a.withIndex()) println(x)
    val l: List<Int> = listOf(4, 5)
    for ((_, x) in l.withIndex()) println(x)
    for ((i, _) in l.withIndex()) println(i)
    val set: Set<Int> = setOf(4, 5)
    for ((i, v) in set.withIndex()) println("$i:$v")
}
