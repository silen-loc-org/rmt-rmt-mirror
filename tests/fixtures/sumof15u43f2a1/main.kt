fun main() {
    val xs = listOf(1, 2, 3)
    val n = xs.filter { it > 1 }.sumOf { it }
    println(n)
    val m = xs.map { it * 2 }.sumOf { it }
    println(m)
    val k = xs.filter { it > 1 }.sumOf { it * 2 }
    println(k)
    println(xs.sumOf { it })
    println(xs.map { it * 2 }.count { it > 2 })
    println(xs.filter { it > 1 }.count { it > 2 })
    println(xs.filter { it > 1 }.first())
}
