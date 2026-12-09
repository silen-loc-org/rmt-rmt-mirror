fun main() {
    val xs = listOf(5, 8, 13)
    println(xs.first { it > 6 })
    println(xs.firstOrNull { it > 100 })
    println(xs.find { it > 9 })
    println(xs.last { it < 10 })
    println(xs.first { it > 1 } + xs.last { it > 1 })
}
