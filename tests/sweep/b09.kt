// Object singletons with state: a registry object, a lazy property, and a counter object.
object IdGen {
    private var next = 100

    fun fresh(): Int = next++

    fun reset() {
        next = 100
    }
}

object Registry {
    private val entries = LinkedHashMap<String, Int>()
    val size: Int
        get() = entries.size

    fun register(name: String): Int {
        val id = entries.getOrPut(name) { IdGen.fresh() }
        return id
    }

    fun lookup(name: String): Int? = entries[name]

    fun names(): List<String> = entries.keys.toList()

    val summary: String by lazy {
        println("computing summary")
        entries.entries.joinToString { "${it.key}#${it.value}" }
    }
}

object Config {
    const val VERSION = "2.1"
    val flags: MutableSet<String> = mutableSetOf("fast")

    fun enable(flag: String): Config {
        flags.add(flag)
        return this
    }

    fun has(flag: String): Boolean = flag in flags
}

class Session(val user: String) {
    val id: Int = IdGen.fresh()

    override fun toString(): String = "Session($user,$id)"
}

interface Clock {
    fun now(): Long
}

object SystemLikeClock : Clock {
    private var ticks = 0L

    override fun now(): Long {
        ticks += 5
        return ticks
    }
}

fun elapsed(clock: Clock, steps: Int): Long {
    var last = 0L
    repeat(steps) { last = clock.now() }
    return last
}

fun main() {
    println(Registry.register("alpha"))
    println(Registry.register("beta"))
    println(Registry.register("alpha"))
    println(Registry.size)
    println(Registry.lookup("gamma") ?: "unknown")
    println(Registry.names())

    println("before lazy")
    println(Registry.summary)
    println(Registry.summary.length)

    println(Config.VERSION)
    Config.enable("debug").enable("trace")
    println(Config.has("trace") to Config.has("slow"))
    println(Config.flags.sorted())

    val s1 = Session("ann")
    val s2 = Session("ben")
    println("$s1 $s2")
    println(IdGen.fresh())
}
