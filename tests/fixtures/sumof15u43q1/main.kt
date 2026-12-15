fun f(x: Int): Int = x + 1

fun g(list: List<Int>): Int {
    val s = f(list.sumOf { it })
    return s
}

fun h(list: List<Int>): Long {
    return list.sumOf { it }.toLong()
}

fun k(list: List<Int>): Int {
    val s = f(list.map { it }.count())
    return s
}

fun m(list: List<Int>): Int {
    val s = f(list.filter { it > 0 }.count())
    return s
}

fun n(list: List<Int>): Int {
    return f(list.count {
        it > 0
    })
}

fun main() {
    println(g(listOf(1, 2)))
    println(h(listOf(1, 2)))
    println(k(listOf(1)))
    println(m(listOf(1)))
    println(n(listOf(1)))
}
