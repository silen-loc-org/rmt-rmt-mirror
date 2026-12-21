fun f(): List<Int> = listOf(5, 6, 7, 8)

fun main() {
    println(listOf(5, 6, 7, 8).run { size })
    println(f().run { size })
    println(listOf(5, 6, 7, 8).run { this.size + 1 })
    println(arrayOf(5, 6, 7, 8).run { size })
    val xs = listOf(1, 2)
    println(xs.run { size })
    val n = listOf(5, 6, 7, 8).run { size }
    println(n)
}

fun parts(): String {
    val (u, v) = "a.b".split('.').run { Pair(this[0], this.size) }
    return u + v
}
