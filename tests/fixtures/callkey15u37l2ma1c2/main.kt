class W<T>(val v: T)

fun r(a: List<Long>, b: List<Any>): String = "" + a + b

fun h(a: MutableList<Any?>, b: MutableList<Any?>): String = "" + a + b

fun k(a: W<Long>, b: W<Any>): String = "" + a.v + b.v

fun u(a: List<Any>, b: List<Any>): String = "" + a + b

fun two(a: Runnable, b: Runnable): Int = 2

fun main(args: Array<String>) {
    val n: Int = 7
    println(r(listOf(3), listOf("n")))
    println(h(mutableListOf(), mutableListOf("a")))
    println(k(W(3), W("q")))
    println(u(listOf(emptyList<String>()), listOf(2, "x")))
    val p: Pair<List<Any?>, List<String>> = Pair(listOf(), listOf("s"))
    println(p)
    println(listOf(3).size + listOf(n).size)
    println(two(Runnable { println("a") }, Runnable { println("b") }))
    val x: MutableList<Any?> = if (args.size > 5) mutableListOf() else mutableListOf("a")
    println(x)
}
