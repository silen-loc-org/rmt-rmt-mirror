// A nested generic class's type parameter is numbered after the outer class's parameters.
sealed class Box<R> {
    class Full<R>(val value: R) : Box<R>()
    class Empty<R> : Box<R>()
}

fun main() {
    val b: Box<Int> = Box.Full(3)
    println(b is Box.Full<*>)
}
