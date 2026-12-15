fun countBy(items: List<String>, key: (String) -> Int) = items.groupingBy(key).eachCount()

fun sortByKey(xs: List<String>, sel: (String) -> Int) = xs.sortedBy(sel)

fun sortDesc(xs: List<String>, sel: (String) -> Int) = xs.sortedByDescending(sel)

fun cmpBy(sel: (String) -> Int): Comparator<String> = compareBy(sel)

fun main() {
    println(countBy(listOf("a", "bb", "cc")) { it.length })
    println(sortByKey(listOf("bb", "a")) { it.length })
    println(sortDesc(listOf("bb", "a")) { it.length })
    println(listOf("bb", "a").sortedWith(cmpBy { it.length }))
}
