// Row 15u43c3b: an inline library call that makes an anonymous object (`groupingBy`, `sortedBy`,
// `sortedByDescending`, `compareBy`) with a function value of the caller (a parameter) instead of a lambda literal.
// The copy keeps the value in a field and calls it.
fun countBy(items: List<String>, key: (String) -> Int) = items.groupingBy(key).eachCount()

fun sortByKey(xs: List<String>, sel: (String) -> Int) = xs.sortedBy(sel)

fun sortDesc(xs: List<String>, sel: (String) -> Int) = xs.sortedByDescending(sel)

fun cmpBy(sel: (String) -> Int): Comparator<String> = compareBy(sel)

fun main() {
    val raw = listOf("a", "bb", "cc", "bb")
    println(countBy(raw) { it.length })
    println(sortByKey(raw) { it.length })
    println(sortDesc(raw) { it.length }.take(2))
    println(raw.sortedWith(cmpBy { it.length }))
    val selector: (String) -> Int = { it.hashCode() % 7 }
    println(countBy(raw, selector))
    println(sortByKey(raw, selector))
}
