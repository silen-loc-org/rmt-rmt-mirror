fun a(n: Int) {
    println(n.let { it + 1L })
}

fun b() {
    println(5.let { it * 3L })
}

fun c(): Long = 7.let { it.toLong() + 2L }

fun main() {
    a(4)
    b()
    println(c())
    println(9.let { it + 10L } + 1L)
}
