sealed class Box<R> {
    class Full<R>(val value: R) : Box<R>()
    class Empty<R> : Box<R>()
    fun <T> map(f: (R) -> T): T? = when (this) {
        is Full -> f(value)
        is Empty -> null
    }
}
fun main() {
    val b: Box<Int> = Box.Full(3)
    println(b.map { it * 2 })
}
