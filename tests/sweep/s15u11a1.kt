// withIndex destructuring over a Set and a List with `_` components, and an Array with `_` components.
fun main() {
    val l: List<Int> = listOf(4, 5, 6)
    for ((_, x) in l.withIndex()) println(x * 2)
    for ((i, _) in l.withIndex()) println(i + 100)
    val s: Set<Int> = setOf(7, 8)
    for ((i, v) in s.withIndex()) println("$i:$v")
    val a: Array<Int> = arrayOf(1, 2, 3)
    for ((i, _) in a.withIndex()) println("i$i")
    for ((_, x) in a.withIndex()) println(x + 1)
    val ints = intArrayOf(9, 10)
    var total = 0
    for ((i, v) in ints.withIndex()) total += i * v
    println(total)
}
