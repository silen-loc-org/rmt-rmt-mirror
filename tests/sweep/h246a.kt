abstract class Base(val label: String) {
    protected open val tag: String = "base"

    init {
        println("init Base label=$label weight=${describe()}")
    }

    protected abstract fun weight(): Int

    open fun describe(): String = "$label/${weight()}"

    fun total(): Int = weight() * 2
}

open class Mid(label: String, private val extra: Int) : Base(label) {
    override val tag: String = "mid"

    protected override fun weight(): Int = extra + 1

    override fun describe(): String = "mid(" + super.describe() + ")"
}

class Leaf(label: String, extra: Int) : Mid(label, extra) {
    override fun weight(): Int = super.weight() * 10

    override fun describe(): String = "leaf[" + super.describe() + "] tag=" + tag

    fun peek(): String = tag
}

interface Named {
    val name: String
    val shout: String get() = name.uppercase() + "!"
    fun greet(): String = "hi $name"
}

class Person(override val name: String) : Named {
    override fun greet(): String = "hello, " + super.greet()
}

abstract class Counter {
    protected var count: Int = 0
    abstract val step: Int

    fun tick(): Int {
        count += step
        return count
    }
}

class ByTwo : Counter() {
    override val step: Int = 2

    fun reset() {
        count = 0
    }
}

fun main() {
    val l = Leaf("alpha", 4)
    println(l.describe())
    println(l.total())
    println(l.peek())
    val m: Base = Mid("beta", 1)
    println(m.describe())
    println(m.total())
    val p = Person("ann")
    println(p.greet())
    println(p.shout)
    println(p.name.length)
    val c = ByTwo()
    repeat(3) {
        print(c.tick())
        print(' ')
    }
    println()
    c.reset()
    println(c.tick())
    val all: List<Base> = listOf(Leaf("x", 0), Mid("y", 9), Leaf("z", 2))
    println(all.map { it.total() })
    println(all.sumOf { it.describe().length })
    val named: List<Named> = listOf(p, object : Named {
        override val name = "anon"
    })
    named.forEach { println(it.greet() + " / " + it.shout) }
}
