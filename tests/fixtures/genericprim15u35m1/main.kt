// An override of a generic member with a primitive result: `next()` returns `Int` in `Counter`, and the
// bridge of `Source<Int>` returns the wrapper. The metadata of `Counter` lists the primitive result.
interface Source<out T> {
    fun next(): T
}

class Counter(private var n: Int) : Source<Int> {
    override fun next(): Int = n++
}

fun main() {
    val src: Source<Int> = Counter(5)
    println(src.next())
    println(Counter(7).next())
}
