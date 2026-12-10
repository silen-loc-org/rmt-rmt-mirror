// A plugin registry as an object singleton: init blocks, state kept in maps, a nested object with its own
// state, lazy values, a factory map of constructors, and an enum-keyed table, all used from main.
enum class Kind { SOURCE, FILTER, SINK }

interface Plugin {
    val name: String
    val kind: Kind
    fun run(input: List<Int>): List<Int>
}

class Doubler : Plugin {
    override val name = "doubler"
    override val kind = Kind.FILTER
    override fun run(input: List<Int>): List<Int> = input.map { it * 2 }
}

class Evens : Plugin {
    override val name = "evens"
    override val kind = Kind.FILTER
    override fun run(input: List<Int>): List<Int> = input.filter { it % 2 == 0 }
}

class Counter(override val name: String) : Plugin {
    override val kind = Kind.SINK
    var seen = 0
        private set

    override fun run(input: List<Int>): List<Int> {
        seen += input.size
        return input
    }
}

object Registry {
    private val factories = LinkedHashMap<String, () -> Plugin>()
    private val created = mutableListOf<String>()
    val byKind = HashMap<Kind, MutableList<String>>()

    init {
        register("doubler") { Doubler() }
        register("evens") { Evens() }
        register("counter") { Counter("counter") }
        created.add("init")
    }

    fun register(key: String, factory: () -> Plugin) {
        factories[key] = factory
        created.add("reg:$key")
    }

    fun create(key: String): Plugin? {
        val f = factories[key] ?: return null
        val p = f()
        byKind.getOrPut(p.kind) { mutableListOf() }.add(p.name)
        return p
    }

    fun log(): List<String> = created.toList()

    object Stats {
        var lookups = 0
            private set

        fun record(hit: Boolean) {
            lookups++
            if (!hit) lookups += 10
        }
    }
}

val defaultPipeline: List<String> by lazy {
    println("loading defaults")
    listOf("doubler", "evens", "counter")
}

fun main() {
    println(Registry.log())
    val names = listOf("doubler", "missing", "evens", "counter")
    val built = names.map { key ->
        val p = Registry.create(key)
        Registry.Stats.record(p != null)
        p
    }
    println(built.map { it?.name })
    println(Registry.Stats.lookups)
    var data = listOf(1, 2, 3, 4, 5, 6)
    for (p in built.filterNotNull()) {
        data = p.run(data)
        println("${p.name} -> $data")
    }
    val counter = built.last() as Counter
    println(counter.seen)
    println(Registry.byKind.toSortedMap(compareBy<Kind> { it.ordinal }))
    println(defaultPipeline.size)
    println(defaultPipeline.first())
    Registry.register("late") { Evens() }
    println(Registry.create("late")?.kind)
    println(Registry.log().takeLast(2))
    println(Kind.entries.map { it.name.lowercase() })
}
