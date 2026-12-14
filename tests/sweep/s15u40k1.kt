class Holder(val label: String)

fun pick(flag: Boolean): String {
    lateinit var s: String
    val get = { s }
    if (flag) s = "yes" else s = "no"
    return get() + s
}

fun readBefore(): Int {
    lateinit var h: Holder
    val get = { h.label.length }
    return get()
}

fun counter(n: Int): Int {
    lateinit var step: (Int) -> Int
    step = { k -> if (k <= 0) 0 else 1 + step(k - 1) }
    return step(n)
}

fun fibs(): Long {
    lateinit var fib: (Int) -> Long
    fib = { n -> if (n < 2) n.toLong() else fib(n - 1) + fib(n - 2) }
    return fib(12)
}

fun typed(): Int {
    lateinit var list: List<Int>
    val size = { list.size }
    list = listOf(1, 2, 3)
    return size() + list.size
}

fun main() {
    println(pick(true))
    println(pick(false))
    try {
        println(readBefore())
    } catch (e: UninitializedPropertyAccessException) {
        println("early: " + e.message)
    }
    println(counter(4))
    println(fibs())
    println(typed())
}
