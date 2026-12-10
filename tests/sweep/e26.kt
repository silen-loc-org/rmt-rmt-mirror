// Callable configuration: a class with operator invoke and get, a lookup table built with a lambda
// receiver DSL, operator contains on a range-like class, and an Iterable with operator iterator.
class Config(private val values: MutableMap<String, String>) {
    operator fun get(key: String): String = values[key] ?: "<$key?>"

    operator fun set(key: String, value: String) {
        values[key] = value
    }

    operator fun invoke(vararg keys: String): List<String> = keys.map { this[it] }

    operator fun contains(key: String): Boolean = key in values

    operator fun plusAssign(pair: Pair<String, String>) {
        values[pair.first] = pair.second
    }

    fun section(prefix: String): Map<String, String> =
        values.filterKeys { it.startsWith("$prefix.") }.mapKeys { it.key.removePrefix("$prefix.") }
}

class Table {
    private val rows = mutableListOf<Pair<String, Int>>()

    fun row(name: String, value: Int) {
        rows.add(name to value)
    }

    operator fun contains(name: String): Boolean = rows.any { it.first == name }

    operator fun iterator(): Iterator<Pair<String, Int>> = rows.iterator()

    operator fun get(name: String): Int = rows.firstOrNull { it.first == name }?.second ?: -1
}

fun table(init: Table.() -> Unit): Table = Table().apply(init)

class Span(val from: Int, val to: Int) {
    operator fun contains(x: Int): Boolean = x in from..to

    operator fun iterator(): Iterator<Int> = (from..to).iterator()
}

class Adder(private val base: Int) {
    operator fun invoke(x: Int): Int = base + x
}

fun main() {
    val cfg = Config(linkedMapOf("app.name" to "rmt", "app.mode" to "fast", "log.level" to "warn"))
    println(cfg["app.name"])
    println(cfg["missing"])
    cfg["log.level"] = "debug"
    println(cfg("app.mode", "log.level", "nope"))
    println("app.mode" in cfg)
    println("zzz" in cfg)
    cfg += "app.port" to "8080"
    println(cfg["app.port"])
    println(cfg.section("app"))
    println(cfg.section("log"))
    val t = table {
        row("alpha", 1)
        row("beta", 22)
        row("gamma", 333)
    }
    println("beta" in t)
    println(t["gamma"] + t["delta"])
    for ((name, value) in t) println("$name:$value")
    val span = Span(3, 6)
    println(4 in span)
    println(9 in span)
    var total = 0
    for (x in span) total += x
    println(total)
    val add5 = Adder(5)
    println(add5(10))
    println(listOf(1, 2, 3).map { add5(it) })
    println(Adder(1)(Adder(2)(3)))
}
