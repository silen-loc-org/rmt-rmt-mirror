// Open properties with backing fields, overrides, and initialization order in a class chain.
open class Counter(start: Int) {
    protected open var step: Int = 1
    private var value: Int = start
    val history = mutableListOf<Int>()

    init {
        history.add(start)
    }

    open val label: String
        get() = "counter@$value"

    fun tick(): Int {
        value += step
        history.add(value)
        return value
    }

    fun current(): Int = value
}

class DoubleCounter(start: Int) : Counter(start) {
    override var step: Int = 2
        set(v) {
            field = if (v < 1) 1 else v
        }

    override val label: String
        get() = "double:${super.label}"

    fun bump(times: Int): Int {
        repeat(times) { tick() }
        return current()
    }
}

open class Base(val tag: String) {
    open val size: Int = tag.length

    init {
        println("Base init tag=$tag size=$size")
    }
}

class Derived(tag: String, private val extra: Int) : Base(tag) {
    override val size: Int = tag.length + extra

    init {
        println("Derived init size=$size extra=$extra")
    }
}

class Accumulator {
    var total: Int = 0
        private set

    var lastDelta: Int = 0
        private set

    fun add(delta: Int): Accumulator {
        lastDelta = delta
        total += delta
        return this
    }
}

fun main() {
    val c = Counter(5)
    c.tick()
    println(c.label)
    println(c.history)

    val d = DoubleCounter(10)
    println(d.label)
    println(d.bump(3))
    println(d.history)

    val neg = DoubleCounter(0)
    neg.tick()
    println(neg.current())

    val der = Derived("hello", 3)
    println(der.size)
    println(der.tag)

    val acc = Accumulator().add(4).add(-1).add(10)
    println("total=${acc.total} last=${acc.lastDelta}")
}
