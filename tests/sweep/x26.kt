class Box<out T>(val v: T) { fun <R> map(f: (T) -> R): Box<R> = Box(f(v)) }
fun main() { val b = Box(3).map { it * 2 }.map { "v$it" }; println(b.v) }
