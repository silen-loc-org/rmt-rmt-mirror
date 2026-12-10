sealed class Box<R>
class Full<R>(val value: R) : Box<R>()
class Empty<R> : Box<R>()
fun <R> ext(b: Full<R>, f: (R) -> Int): Int = when (b) {
    is Full -> f(b.value)
    else -> 0
}
fun main() {
    println(ext(Full(3)) { it * 2 })
}
