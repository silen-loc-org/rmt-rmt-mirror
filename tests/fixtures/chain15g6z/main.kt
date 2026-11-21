fun f(xs: List<Int>): List<Int> {
    return xs.map { it + 1 }.map { it * 2 }
}

fun main() {
    println(f(listOf(1, 2)))
}
