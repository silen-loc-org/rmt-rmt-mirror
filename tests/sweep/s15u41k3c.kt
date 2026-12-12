// `for` over `values` of a `SortedMap` or `NavigableMap` with a primitive element: a platform `Long!` or `Double!`, cast to
// its exact wrapper and checked (`checkNotNull`) where it is printed. A `TreeMap` or `Map` value is `Number` with no check.
import java.util.NavigableMap
import java.util.SortedMap
import java.util.TreeMap

class Ledger(private val sorted: SortedMap<String, Long>, private val nav: NavigableMap<String, Double>) {
    fun dump() {
        for (v in sorted.values) println(v)
        for (v in sorted.values) {
            println(v)
            println(v)
        }
        for (v in nav.values) println(v)
    }

    fun shifted(): Long {
        var total = 0L
        for (v in sorted.values) total += v + 1L
        return total
    }
}

fun main() {
    val m = TreeMap<String, Long>()
    m["a"] = 1L
    m["b"] = 2L
    val d = TreeMap<String, Double>()
    d["x"] = 1.5
    Ledger(m, d).dump()
    println(Ledger(m, d).shifted())
    println(m.values.sum())
}
