// Boolean boxing through generic holders: flags as type arguments, predicates and tri-state logic.
@JvmInline
value class Enabled(val on: Boolean)

class Toggle<T>(var state: T) {
    fun flip(f: (T) -> T): T {
        val old = state
        state = f(state)
        return old
    }
}

fun <T> pairUp(a: T, b: T): List<T> = listOf(a, b)

fun <T> allMatch(xs: List<T>, p: (T) -> Boolean): Boolean = xs.all(p)

fun xorAll(xs: List<Boolean>): Boolean = xs.fold(false) { acc, b -> acc xor b }

fun tri(a: Boolean?, b: Boolean?): Boolean? = when {
    a == false || b == false -> false
    a == true && b == true -> true
    else -> null
}

fun main() {
    val t = Toggle(false)
    println(t.flip { !it })
    println(t.state)
    println(t.flip { it || true })
    println(t.state)
    val e = Toggle(Enabled(true))
    println(e.flip { Enabled(!it.on) })
    println(e.state)
    println(e.state.on)
    val opt = Toggle<Boolean?>(null)
    println(opt.flip { it ?: true })
    println(opt.state)
    println(opt.flip { if (it == true) null else true })

    println(pairUp(true, false))
    println(pairUp(Enabled(false), Enabled(true)))
    println(pairUp<Boolean?>(null, true))
    println(allMatch(listOf(true, true)) { it })
    println(allMatch(listOf(Enabled(true), Enabled(false))) { it.on })
    println(allMatch(emptyList<Boolean>()) { !it })
    println(xorAll(listOf(true, true, true)))
    println(xorAll(listOf(false)))

    println(tri(true, true))
    println(tri(true, null))
    println(tri(null, false))
    println(tri(null, null))
    println(listOf(tri(true, false), tri(null, true)))

    val flags = mapOf("debug" to true, "trace" to false, "beta" to true)
    println(flags)
    println(flags.filterValues { it }.keys.sorted())
    println(flags.values.count { !it })
    println(flags.mapValues { it.value.not() })
    val boolMap: MutableMap<Boolean, MutableList<String>> = mutableMapOf()
    for ((k, v) in flags) boolMap.getOrPut(v) { mutableListOf() }.add(k)
    println(boolMap)
    println(boolMap[true]?.sorted())
    println(boolMap[false])

    val conds = listOf(true, false, true).withIndex().filter { it.value }.map { it.index }
    println(conds)
    println(listOf(true, false).zip(listOf('y', 'n')))
    println(listOf<Boolean?>(true, null).map { it?.compareTo(false) })
    println(true.compareTo(false))
    println(maxOf(false, true))
    println(listOf(false, true, false).sorted())
    println(listOf(Enabled(true), Enabled(false)).sortedBy { it.on })
    println(Enabled(true).hashCode() != Enabled(false).hashCode())
    println(true.toString() + false.toString().length)
}
