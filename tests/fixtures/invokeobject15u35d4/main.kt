class Holder(val apply: (Int, Int) -> Int)

fun use(h: Holder, a: Int, b: Int, list: ArrayDeque<Int>, m: MutableList<Int>) {
    list.addLast(h.apply(a, b))
    m.add(h.apply(a, b))
}

fun <T> f(t: T): T = t

fun asInt(g: (Int, Int) -> Int): Int = f(g(1, 2))

fun main() {
    val l = ArrayDeque<Int>()
    use(Holder { a, b -> a + b }, 1, 2, l, mutableListOf())
    println(l.single())
    println(asInt { a, b -> a * b })
}
