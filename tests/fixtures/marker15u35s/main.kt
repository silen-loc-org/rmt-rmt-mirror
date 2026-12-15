// The inline marker of a call in a local function takes the local function's own number (`outer$fib$1`),
// and the enclosing function's `map` keeps `$outer$1`. Pending: the virtual lines of the local function's
// inlined calls come before the body's (kotlinc numbers the body first).
fun outer(limit: Int): Long {
    val first = (0..limit).map { it.toLong() }
    fun fib(n: Int): Long {
        listOf(n.toLong()).map { it + 1 }
        return n.toLong()
    }
    return first.map { fib(it.toInt()) }.sum()
}

fun main() {
    println(outer(3))
}
