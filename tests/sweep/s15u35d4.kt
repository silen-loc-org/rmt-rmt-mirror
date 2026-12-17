// Function-typed values whose Int result goes to Object parameters: addLast, List.add, a generic fun, and a boxed Int.
class Holder(val apply: (Int, Int) -> Int)

fun <T> ident(t: T): T = t

fun fill(h: Holder, list: ArrayDeque<Int>, m: MutableList<Int>) {
    list.addLast(h.apply(3, 4))
    m.add(h.apply(5, 6))
    list.addLast(ident(h.apply(7, 8)))
}

fun asInt(g: (Int, Int) -> Int): Int = ident(g(1, 2))

fun main() {
    val l = ArrayDeque<Int>()
    val m = mutableListOf<Int>()
    fill(Holder { a, b -> a * b + 1 }, l, m)
    println(l)
    println(m)
    println(asInt { a, b -> a - b })
    val x: Int = Holder { a, b -> a + b }.apply(10, 20)
    println(x + 1)
}
