interface Greeter {
    val prefix: String get() = "Hello"
    fun greet(name: String): String = "$prefix, $name!"
    fun shout(name: String): String = greet(name).uppercase()
}

interface Counter2 {
    fun bump(): Int
    val seen: Int
}

class SimpleCounter : Counter2 {
    private var n = 0
    override fun bump(): Int = ++n
    override val seen: Int get() = n
}

class Polite : Greeter {
    override val prefix: String = "Good day"
}

class Loud(private val inner: Greeter) : Greeter by inner {
    override fun greet(name: String): String = inner.greet(name) + "!!"
}

class CountingCounter(private val base: Counter2) : Counter2 by base {
    var calls = 0
    override fun bump(): Int {
        calls++
        return base.bump() * 10
    }
}

interface Named {
    val label: String
    fun tag(): String = "[$label]"
}

interface Scored {
    val score: Int
    fun tag(): String = "score:$score"
}

class Player(override val label: String, override val score: Int) : Named, Scored {
    override fun tag(): String = super<Named>.tag() + " " + super<Scored>.tag()
}

abstract class Animal(val legs: Int) {
    abstract fun sound(): String
    open fun describe(): String = "${javaClass.simpleName} with $legs legs says ${sound()}"
}

class Dog : Animal(4) {
    override fun sound(): String = "woof"
}

class Bird : Animal(2) {
    override fun sound(): String = "tweet"
    override fun describe(): String = "bird: " + super.describe()
}

class Lazyish {
    val table: Map<Int, Int> by lazy {
        println("building table")
        (1..5).associateWith { it * it }
    }
    lateinit var owner: String
    fun ownerOrDefault(): String = if (::owner.isInitialized) owner else "nobody"
}

fun main() {
    val p = Polite()
    println(p.greet("Ann"))
    println(p.shout("bob"))
    val l = Loud(p)
    println(l.greet("Cy"))
    println(l.shout("dee"))
    println(l.prefix)

    val base = SimpleCounter()
    val cc = CountingCounter(base)
    println(cc.bump())
    println(cc.bump())
    println("calls=${cc.calls} seen=${cc.seen} base=${base.seen}")
    val asInterface: Counter2 = cc
    println(asInterface.bump() + asInterface.seen)

    val pl = Player("ace", 9)
    println(pl.tag())
    val named: Named = pl
    println(named.tag())

    val zoo: List<Animal> = listOf(Dog(), Bird())
    zoo.forEach { println(it.describe()) }
    println(zoo.sumOf { it.legs })

    val lz = Lazyish()
    println(lz.ownerOrDefault())
    println("before")
    println(lz.table[3])
    println(lz.table.size)
    lz.owner = "eve"
    println(lz.ownerOrDefault())

    val greeters = listOf<Greeter>(Polite(), object : Greeter {
        override fun greet(name: String): String = "Yo $name"
    })
    println(greeters.map { it.greet("z") })
}
