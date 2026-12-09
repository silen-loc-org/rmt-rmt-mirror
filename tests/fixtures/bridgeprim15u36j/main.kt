// Primitive overrides of generic members: an `Int`, `Long`, `Double`, `Boolean` and `Char` parameter of a generic
// `add(x: T)` is read from its erased `Object` by a bridge (`checkcast Number; intValue`, `checkcast Boolean`, `checkcast
// Character`).
interface Acc<T> {
    fun add(x: T): Acc<T>
    fun value(): T
}

class IntAcc(private var total: Int = 0) : Acc<Int> {
    override fun add(x: Int): Acc<Int> {
        total += x
        return this
    }
    override fun value(): Int = total
}

class LongSink : Acc<Long> {
    private var t = 0L
    override fun add(x: Long): Acc<Long> {
        t += x
        return this
    }
    override fun value(): Long = t
}

interface Sink<T> {
    fun put(x: T)
}

class Flags : Sink<Boolean> {
    override fun put(x: Boolean) {
        println(!x)
    }
}

class Letters : Sink<Char> {
    override fun put(x: Char) {
        println(x.code)
    }
}

fun main() {
    val a: Acc<Int> = IntAcc()
    a.add(3).add(4)
    println(a.value())
    val l: Acc<Long> = LongSink()
    println(l.add(5L).value())
    Flags().put(true)
    Letters().put('a')
}
