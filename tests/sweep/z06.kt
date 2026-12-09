// Map<String, Int> and Map<Char, Long>: values read with ?:, !!, +=, getOrPut, getValue, getOrDefault.
fun main() {
    val m = HashMap<String, Int>()
    m["a"] = 1
    m["a"] = m["a"]!! + 4
    println(m["a"])
    println(m["zz"] ?: -7)
    val counts = mutableMapOf<String, Int>()
    for (w in "x y x z x y".split(" ")) {
        counts[w] = (counts[w] ?: 0) + 1
    }
    println(counts)
    val lists = HashMap<String, Int>()
    lists.getOrPut("k") { 10 }
    lists["k"] = lists["k"]!! + 5
    println(lists["k"])
    val r = counts.getOrPut("q") { 0 } + 3
    counts["q"] = r
    println(counts["q"])
    val total = counts.values.sum()
    println(total)
    val bumps = mutableMapOf<Char, Long>()
    for (c in "abcab") bumps[c] = (bumps[c] ?: 0L) + 2L
    println(bumps.entries.sortedBy { it.key }.map { "${it.key}=${it.value}" })
    val byLen: MutableMap<Int, Int> = mutableMapOf()
    for (w in listOf("aa", "b", "cc")) {
        byLen[w.length] = byLen.getOrDefault(w.length, 0) + 1
    }
    println(byLen[2] ?: 0)
    println(byLen.getValue(1))
    val nested = HashMap<String, Int>()
    nested.put("n", nested.getOrDefault("n", 0) + 9)
    nested.merge("n", 1) { a, b -> a * 10 + b }
    println(nested.getValue("n"))
    println(nested.keys.single().length + nested["n"]!!)
}
