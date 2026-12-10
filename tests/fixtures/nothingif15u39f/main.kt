// An `if` whose branch is `Nothing` (`error(..)`, `throw`, `TODO()`) joins with the other branch's type.
fun pick(n: Int): Int {
    val v = if (n > 20) error("too big: $n") else n
    return v
}

fun ret(n: Int): Int {
    return if (n > 20) throw IllegalStateException("x") else n + 1
}

fun elseNothing(n: Int): Int = if (n < 0) n else error("neg $n")

fun lam(xs: List<Int>): List<Int> = xs.map { if (it > 20) error("too big: $it") else it }

fun arg(n: Int): String = "v=" + (if (n < 0) TODO() else n.toString())

fun strNothing(s: String?): String {
    val t = if (s == null) throw IllegalArgumentException("null") else s
    return t
}

fun blockNothing(s: String): Int {
    val n = if (s.isEmpty()) { error("empty") } else s.length
    return n
}

fun whenNothing(n: Int): Int {
    val v = when {
        n > 20 -> error("big $n")
        n < 0 -> -1
        else -> n
    }
    return v
}

fun main() {
    println(pick(3))
    println(ret(4))
    println(elseNothing(-2))
    println(lam(listOf(1, 2)))
    println(arg(5))
    println(strNothing("ok"))
    println(blockNothing("abc"))
    println(whenNothing(7))
}
