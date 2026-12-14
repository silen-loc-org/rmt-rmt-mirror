fun pick(c: Boolean, raw: String): Any {
    val v = if (c) 1 else "a"
    return v
}

fun choose(c: Boolean): Any = if (c) 1 else "a$c"

fun mixed(xs: List<Int>): List<Any> = xs.mapIndexed { i, x -> if (x > 1) i else "x$x" }

fun main() {
    println(pick(true, "q"))
    println(choose(false))
    println(mixed(listOf(1, 2, 3)))
    val l = listOf(1, "a")
    println(l)
}
