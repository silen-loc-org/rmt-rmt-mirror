fun takesMap(m: Map<String, List<String>>): Int = m.size

fun takesNested(l: List<List<Int>>): Int = l.size

fun takesSets(s: Set<Set<Int>>): Int = s.size

fun takesMaps(m: Map<String, Map<Int, Int>>): Int = m.size

fun takesPair(p: Pair<String, List<Int>>): Int = p.second.size

fun takesIntMap(m: Map<String, List<Int>>): Int = m.size

fun main() {
    val m = mapOf("a" to listOf("x"), "b" to emptyList())
    println(takesMap(m))
    println(takesMap(mapOf("a" to listOf("y"), "b" to emptyList())))
    val l = listOf(listOf(1), emptyList())
    println(takesNested(l))
    val declared: List<List<Int>> = listOf(emptyList())
    println(declared)
    val s = setOf(emptySet<Int>(), setOf(2))
    println(takesSets(s))
    val maps = mapOf("a" to emptyMap(), "b" to mapOf(1 to 2))
    println(takesMaps(maps))
    val nulls = listOf(null, "a")
    println(nulls)
    val c = System.currentTimeMillis() > 0L
    val chosen = if (c) emptyList() else listOf(1)
    println(chosen)
    println(takesPair("a" to emptyList()))
    println(takesIntMap(mapOf("a" to emptyList())))
    val inferred = mapOf("a" to emptyList(), "b" to listOf(1))
    println(inferred)
}
