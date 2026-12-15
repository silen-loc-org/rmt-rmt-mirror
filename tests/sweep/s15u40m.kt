// `is` checks on locals built by a constructor call, after a call that takes the local (row 15u40m).
interface Sink<in T> {
    fun accept(item: T): Boolean
}

class Queue<T>(val items: List<T>) : Sink<T> {
    override fun accept(item: T): Boolean = items.isEmpty()
}

class Other : Sink<Int> {
    override fun accept(item: Int): Boolean = true
}

fun fill(dst: Sink<Int>, values: List<Int>) {
    for (v in values) dst.accept(v)
}

fun main() {
    fill(Queue(emptyList()), listOf(7, 8))
    val sink: Sink<Int> = Queue(listOf(0))
    fill(sink, listOf(1, 2))
    println(sink is Queue<*>)
    println(sink is Other)
    val any: Any = Queue(listOf("x"))
    println(any is Queue<*>)
    println(any is Sink<*>)
    var later: Sink<Int> = Queue(listOf(3))
    println(later is Queue<*>)
    val plain = Other()
    println(plain is Sink<*>)
}
