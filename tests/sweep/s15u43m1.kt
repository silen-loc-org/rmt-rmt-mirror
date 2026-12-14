// Values of an intersection of interfaces (`Comparable<*> & Serializable`) from Int and String: `if`, `when`,
// a lambda result, a local, a function return and a list element type.
fun pick(c: Boolean): Any {
    val v = if (c) 1 else "a"
    return v
}

fun choose(c: Boolean): Any = if (c) 1 else "a$c"

fun sign(k: Int): Any = when (k) {
    0 -> 10
    1 -> "one"
    else -> k.toString()
}

fun mixed(xs: List<Int>): List<Any> = xs.mapIndexed { i, x -> if (x > 1) i else "x$x" }

fun main() {
    println(pick(true))
    println(pick(false))
    println(choose(false))
    println(choose(true))
    println(sign(0) to sign(1) to sign(7))
    println(mixed(listOf(1, 2, 3)))
    val l = listOf(1, "a")
    println(l)
    println(l.map { it.hashCode() == it.hashCode() })
}
