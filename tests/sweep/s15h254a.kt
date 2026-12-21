val byLength: (List<String>) -> String = { w ->
    w.sortedWith(compareBy<String> { it.length }.thenByDescending { it }).first()
}

val inMap: (List<List<Int>>) -> List<Int> = { groups ->
    groups.map { g -> g.sortedWith(compareByDescending<Int> { it }) }.first()
}

fun pick(): (List<Int>) -> Int = { w -> w.sortedWith(compareBy<Int> { -it }).first() }

fun windows(xs: List<Int>): List<Int> = xs.windowed(2, 1) { x ->
    x.sortedWith(compareByDescending<Int> { it }).first()
}

fun main() {
    println(byLength(listOf("ccc", "a", "bb", "aa")))
    println(inMap(listOf(listOf(1, 3, 2), listOf(9, 4))))
    println(pick()(listOf(5, 8, 2)))
    println(windows(listOf(4, 9, 1, 7)))
}
