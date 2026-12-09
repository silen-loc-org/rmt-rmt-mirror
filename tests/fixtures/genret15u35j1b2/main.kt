// A source member that overrides a generic member (`Source<T>.next(): T`) with a primitive result: its JVM result is the
// wrapper, and a call through the class names that descriptor and unboxes it (derived from kotlinc output).
interface Source<T> { fun next(): T }
class Counter(private var n: Int) : Source<Int> {
    override fun next(): Int = n++
}
fun main() {
    val c = Counter(3)
    println(c.next())
    val s: Source<Int> = c
    println(s.next())
}
