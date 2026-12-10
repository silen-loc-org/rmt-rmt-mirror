// reified type dispatch in when, typed registries and generic parsing of mixed inputs.
@JvmInline
value class Celsius(val deg: Double)

@JvmInline
value class Id(val raw: Int)

inline fun <reified T> kindOf(x: Any?): String = when (x) {
    is T -> "yes"
    is Id -> "id"
    is Celsius -> "temp"
    is Int -> "int"
    else -> "none"
}

inline fun <reified T : Any> firstOfType(xs: List<Any>): T? {
    for (x in xs) {
        if (x is T) return x
    }
    return null
}

inline fun <reified T : Any> typedMap(xs: List<Any>, f: (T) -> String): List<String> =
    xs.filterIsInstance<T>().map(f)

class Registry {
    @PublishedApi
    internal val byType = LinkedHashMap<String, MutableList<Any>>()

    inline fun <reified T : Any> register(x: T) {
        val key = T::class.simpleName ?: "anon"
        byType.getOrPut(key) { ArrayList() }.add(x)
    }

    fun summary(): Map<String, Int> = byType.mapValues { it.value.size }

    fun items(key: String): List<Any> = byType[key] ?: emptyList()
}

fun main() {
    println(kindOf<Id>(Id(4)))
    println(kindOf<Id>(Celsius(1.0)))
    println(kindOf<Celsius>(Celsius(2.0)))
    println(kindOf<String>(12))
    println(kindOf<String>("s"))
    println(kindOf<Double>(null))
    println(kindOf<Long>(5L))

    val mixed: List<Any> = listOf(Id(1), "text", Celsius(21.5), 7, Id(2), 'c')
    println(firstOfType<Id>(mixed))
    println(firstOfType<Celsius>(mixed))
    println(firstOfType<Boolean>(mixed))
    println(firstOfType<Char>(mixed))
    println(firstOfType<Int>(mixed))
    println(typedMap<Id>(mixed) { "id#${it.raw}" })
    println(typedMap<Celsius>(mixed) { "${it.deg}C" })
    println(typedMap<Int>(mixed) { (it * 3).toString() })
    println(typedMap<String>(mixed) { it.reversed() })
    println(typedMap<Char>(mixed) { it.uppercase() })

    val reg = Registry()
    reg.register(Id(10))
    reg.register(Id(11))
    reg.register(Celsius(-3.0))
    reg.register("hello")
    reg.register(42)
    println(reg.summary())
    println(reg.items("Id"))
    println(reg.items("Celsius"))
    println(reg.items("String"))
    println(reg.items("Nothing"))
    println(reg.summary().keys.sorted())

    val raw = listOf("12", "3.5", "x", "true", "-9")
    val asInts = raw.mapNotNull { it.toIntOrNull() }
    val asDoubles = raw.mapNotNull { it.toDoubleOrNull() }
    val asBools = raw.mapNotNull { it.toBooleanStrictOrNull() }
    println(asInts)
    println(asDoubles)
    println(asBools)
    println(asInts.map { Id(it) })
    println(asDoubles.map { Celsius(it) })
    println(asBools.map { !it })
    println(listOf(kindOf<Int>(asInts[0]), kindOf<Int>(asDoubles[0])))
}
