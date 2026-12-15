fun <T, K> countLit(xs: List<T>, f: (T) -> K) = xs.groupingBy { f(it) }.eachCount()

fun <K> tally(xs: List<String>, f: (String) -> K) = xs.groupingBy { f(it) }.eachCount()

fun <T : Comparable<T>> s(xs: List<T>) = xs.sortedBy { it }

fun <T, K> countBy(items: List<T>, key: (T) -> K): Map<K, Int> = items.groupingBy(key).eachCount()

fun main() {
    println(countLit(listOf("a", "bb", "cc"), { it.length }))
    println(tally(listOf("a", "bb", "cc"), { it.length }))
    println(s(listOf(3, 1, 2)))
    println(countBy(listOf("x", "yy", "zz")) { it.length })
}
