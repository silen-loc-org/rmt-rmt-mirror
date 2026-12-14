fun main() {
    val k = 5
    println(listOf(1, 2).map { it * 2 }.let { it.size })
    println(listOf(3, 4, 5).map { it * k }.let { it.size })
    println(listOf(1, 2).filter { it > 1 }.let { it.size })
}
