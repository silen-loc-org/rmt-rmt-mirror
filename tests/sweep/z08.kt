// Overriding generic members with primitive types: `override fun get(): Int` for `Source<T>.get(): T`.
interface Source<T> {
    fun get(): T
}

class IntSource(private val base: Int) : Source<Int> {
    override fun get(): Int = base * 2
}

class LongSource : Source<Long> {
    override fun get(): Long = 1L shl 40
}

abstract class Holder<T> {
    abstract fun load(i: Int): T
    fun loadAll(n: Int): List<T> = List(n) { load(it) }
}

class SquareHolder : Holder<Int>() {
    override fun load(i: Int): Int = i * i
}

fun <T> readTwice(s: Source<T>): Pair<T, T> = Pair(s.get(), s.get())

fun main() {
    val s: Source<Int> = IntSource(21)
    println(s.get() + 1)
    println(readTwice(s))
    val l: Source<Long> = LongSource()
    println(l.get() + 1)
    println(readTwice(LongSource()).first)
    val h: Holder<Int> = SquareHolder()
    println(h.load(5) * 2)
    println(h.loadAll(4))
    println(h.loadAll(3).sum())
    val raw: Source<*> = IntSource(4)
    println(raw.get())
    val viaBase: Holder<Int> = object : Holder<Int>() {
        override fun load(i: Int): Int = -i
    }
    println(viaBase.loadAll(3))
}
