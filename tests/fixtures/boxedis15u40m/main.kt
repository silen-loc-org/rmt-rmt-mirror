// `is` on a local built by a constructor call: kotlinc folds an `is` of the constructed class to `true`
// (`iconst_1`), and keeps `instanceof` when the class is not the constructed one.
class Plain(val n: Int)

class Queue<T>(val items: List<T>) : Sink<T> {
    override fun accept(item: T): Boolean = items.isEmpty()
}

interface Sink<in T> {
    fun accept(item: T): Boolean
}

class Other : Sink<Int> {
    override fun accept(item: Int): Boolean = true
}

fun main() {
    val plain: Any = Plain(3)
    println(plain is Plain)
    var mutable: Any = Plain(5)
    println(mutable is Plain)
    val queue = Queue(listOf(0))
    println(queue is Sink<*>)
    val sink: Sink<Int> = Queue(listOf(0))
    println(sink is Queue<*>)
    println(sink is Other)
}
