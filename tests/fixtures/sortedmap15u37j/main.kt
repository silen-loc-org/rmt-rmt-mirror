// A destructured `for` over a map of a `Map` subtype that is not `Map` itself: `SortedMap` (the result of
// `toSortedMap()`), `NavigableMap` and `TreeMap`. kotlinc casts the receiver to `Map` for the inline
// `Map.iterator()` (`entrySet().iterator()`), and each entry is a `Map.Entry`. Values are references (the
// primitive-valued `SortedMap` loop is refused, row 15u37j1).

fun sensorReport(bySensor: Map<String, List<Int>>): Int {
    var n = 0
    for ((s, vs) in bySensor.toSortedMap()) {
        n += s.length + vs.size
    }
    return n
}

fun sortedNames(m: java.util.SortedMap<String, String>): Int {
    var n = 0
    for ((k, v) in m) n += k.length + v.length
    return n
}

fun navigableLists(m: java.util.NavigableMap<String, List<Int>>): Int {
    var n = 0
    for ((k, v) in m) n += k.length + v.size
    return n
}

fun treeCounts(m: java.util.TreeMap<String, Int>): Int {
    var n = 0
    for ((k, v) in m) n += k.length + v
    return n
}

fun main() {
    println(sensorReport(mapOf("b" to listOf(1, 2), "a" to listOf(3))))
    val names = java.util.TreeMap<String, String>()
    names.put("ann", "bo")
    println(sortedNames(names))
    val lists = java.util.TreeMap<String, List<Int>>()
    lists.put("c", listOf(1))
    println(navigableLists(lists))
    val counts = java.util.TreeMap<String, Int>()
    counts.put("dd", 4)
    println(treeCounts(counts))
}
